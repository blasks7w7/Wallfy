//! Romanization (lyssna-lyrics' lyric-romanize crate, AGPL-3.0) and optional
//! translation of lyric lines.
use crate::{lyrics::Line, net};
use std::{collections::HashMap, path::Path};

pub use lyric_romanize::RomanizedLine;

/// Readings for each line (Japanese, Chinese, Korean, Cyrillic, Greek, others), keeping
/// word timing so karaoke-style highlighting works on the reading too.
pub fn romanize(lines: &[Line], as_written: bool) -> Vec<Option<RomanizedLine>> {
    let input: Vec<lyric_romanize::Line> = lines
        .iter()
        .map(|line| lyric_romanize::Line {
            text: line.text.clone(),
            romanization: String::new(),
            romanization_words: vec![],
            words: line
                .words
                .iter()
                .map(|w| lyric_romanize::Word { text: w.text.clone(), start_ms: w.start, end_ms: w.end })
                .collect(),
        })
        .collect();
    let options: lyric_romanize::Options =
        serde_json::from_value(serde_json::json!({ "romaji_as_written": as_written })).expect("valid options");
    lyric_romanize::romanize_lines(&input, options)
}

/// Whether any line contains letters outside the Latin script.
#[cfg(test)]
pub fn needs_reading(lines: &[Line]) -> bool {
    lines.iter().flat_map(|l| l.text.chars()).any(|c| c.is_alphabetic() && !c.is_ascii() && !matches!(c, 'À'..='ɏ'))
}

/// Translate lines with Google Translate's web endpoint (the one lyssna uses).
/// Only the lyric text and target language are sent. Results are cached.
pub fn translate(lines: &[String], target: &str, dir: &Path) -> Result<Vec<String>, String> {
    let target: String = target.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(8).collect();
    let key = format!("{target}|{}", lines.join("\n"));
    let file = dir.join("traducciones").join(format!("{:016x}.json", crate::art::fnv(&key)));
    if let Some(cached) = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice::<Vec<String>>(&b).ok()) {
        if cached.len() == lines.len() {
            return Ok(cached);
        }
    }
    let client = net::client().ok_or("Sin conexión")?;
    let unique: Vec<&String> = {
        let mut seen = std::collections::HashSet::new();
        lines.iter().filter(|l| !l.trim().is_empty() && seen.insert(l.as_str())).collect()
    };
    let mut translated: HashMap<&str, String> = HashMap::new();
    // Batches stay well under URL length limits.
    let mut batch: Vec<&String> = vec![];
    let mut size = 0;
    let mut batches = vec![];
    for line in unique {
        if !batch.is_empty() && size + line.len() > 4000 {
            batches.push(std::mem::take(&mut batch));
            size = 0;
        }
        size += line.len() + 1;
        batch.push(line);
    }
    if !batch.is_empty() {
        batches.push(batch);
    }
    for batch in batches {
        let query = batch.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n");
        let value = net::json(client.get("https://translate.googleapis.com/translate_a/single").query(&[
            ("client", "gtx"),
            ("sl", "auto"),
            ("tl", target.as_str()),
            ("dt", "t"),
            ("q", query.as_str()),
        ]))
        .ok_or("El servicio de traducción no respondió. Inténtalo más tarde.")?;
        let parts = value[0].as_array().ok_or("Respuesta de traducción no válida")?;
        let column = |i: usize| -> Vec<String> {
            parts
                .iter()
                .map(|p| p[i].as_str().unwrap_or(""))
                .collect::<String>()
                .trim()
                .split('\n')
                .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
                .collect()
        };
        let (output, input) = (column(0), column(1));
        // Only trust results that line up one to one with what was sent.
        if output.len() == batch.len() {
            for (source, result) in batch.iter().zip(output) {
                if !result.eq_ignore_ascii_case(source.trim()) {
                    translated.insert(source.as_str(), result);
                }
            }
        } else if input.len() != batch.len() {
            continue;
        }
    }
    let result: Vec<String> = lines.iter().map(|l| translated.get(l.as_str()).cloned().unwrap_or_default()).collect();
    if let Ok(bytes) = serde_json::to_vec(&result) {
        let _ = std::fs::create_dir_all(file.parent().unwrap());
        let _ = std::fs::write(&file, bytes);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn romanizes_japanese_and_korean_with_timing() {
        let line = |text: &str| Line { text: text.into(), start: 0.0, end: 1000.0, ..Default::default() };
        let out = romanize(&[line("君の名は"), line("사랑해")], true);
        let ja = out[0].as_ref().unwrap().text.to_lowercase();
        assert!(ja.contains("kimi"), "{ja}");
        let ko = out[1].as_ref().unwrap().text.to_lowercase();
        assert!(ko.contains("sa"), "{ko}");
        assert!(needs_reading(&[line("夜に駆ける")]));
        assert!(!needs_reading(&[line("Canción de amor")]));
    }
}
