//! Opus playback. Symphonia has no Opus codec, and rodio only uses Symphonia's
//! built-in registry, so Ogg Opus is demuxed by Symphonia and decoded by libopus here.
use rodio::{source::SeekError, Source};
use std::{fs::File, num::NonZero, path::Path, sync::LazyLock, time::Duration};
use symphonia::core::{
    audio::SampleBuffer,
    codecs::{CodecRegistry, Decoder, DecoderOptions, CODEC_TYPE_NULL},
    errors::Error,
    formats::{FormatOptions, FormatReader, SeekMode, SeekTo},
    io::MediaSourceStream,
    meta::MetadataOptions,
    probe::Hint,
    units::Time,
};
use symphonia_adapter_libopus::OpusDecoder;

static CODECS: LazyLock<CodecRegistry> = LazyLock::new(|| {
    let mut registry = CodecRegistry::new();
    registry.register_all::<OpusDecoder>();
    registry
});

pub fn is_opus(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("opus"))
}

pub struct OpusSource {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn Decoder>,
    track: u32,
    channels: NonZero<u16>,
    rate: NonZero<u32>,
    duration: Option<Duration>,
    buffer: Vec<f32>,
    position: usize,
}

impl OpusSource {
    pub fn open(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|e| e.to_string())?;
        let stream = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        hint.with_extension("opus");
        let options = FormatOptions { enable_gapless: true, ..Default::default() };
        let probed = symphonia::default::get_probe()
            .format(&hint, stream, &options, &MetadataOptions::default())
            .map_err(|e| e.to_string())?;
        let format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or("El archivo no contiene audio")?;
        let params = track.codec_params.clone();
        let track_id = track.id;
        let decoder = CODECS
            .make(&params, &DecoderOptions::default())
            .map_err(|e| e.to_string())?;
        let channels = params
            .channels
            .map(|c| c.count() as u16)
            .and_then(NonZero::new)
            .ok_or("Número de canales desconocido")?;
        let rate = NonZero::new(params.sample_rate.unwrap_or(48_000)).unwrap();
        let duration = params
            .time_base
            .zip(params.n_frames)
            .map(|(base, frames)| {
                let time = base.calc_time(frames);
                Duration::from_secs(time.seconds) + Duration::from_secs_f64(time.frac)
            });
        Ok(Self {
            format,
            decoder,
            track: track_id,
            channels,
            rate,
            duration,
            buffer: Vec::new(),
            position: 0,
        })
    }

    /// Decode the next packet into `buffer`. Returns false at the end of the stream.
    fn refill(&mut self) -> bool {
        loop {
            let packet = match self.format.next_packet() {
                Ok(packet) => packet,
                Err(Error::ResetRequired) => {
                    self.decoder.reset();
                    continue;
                }
                Err(_) => return false,
            };
            if packet.track_id() != self.track {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(decoded) => {
                    if decoded.frames() == 0 {
                        continue;
                    }
                    let mut samples = SampleBuffer::<f32>::new(decoded.capacity() as u64, *decoded.spec());
                    samples.copy_interleaved_ref(decoded);
                    self.buffer.clear();
                    self.buffer.extend_from_slice(samples.samples());
                    self.position = 0;
                    return true;
                }
                // A damaged packet is skipped, like other players do.
                Err(Error::DecodeError(_)) => continue,
                Err(_) => return false,
            }
        }
    }
}

impl Iterator for OpusSource {
    type Item = rodio::Sample;
    fn next(&mut self) -> Option<Self::Item> {
        if self.position >= self.buffer.len() && !self.refill() {
            return None;
        }
        let sample = self.buffer[self.position];
        self.position += 1;
        Some(sample)
    }
}

impl Source for OpusSource {
    fn current_span_len(&self) -> Option<usize> {
        // Channels and rate never change within an Opus stream.
        None
    }
    fn channels(&self) -> rodio::ChannelCount {
        self.channels
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        self.duration
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time { time: Time::from(pos.as_secs_f64()), track_id: Some(self.track) },
            )
            .map_err(|e| SeekError::Other(std::sync::Arc::new(e)))?;
        self.decoder.reset();
        self.buffer.clear();
        self.position = 0;
        Ok(())
    }
}
