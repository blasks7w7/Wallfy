# Wallfy

**Español** · [English](README.md)

Reproductor local de música para Linux y Windows, escrito en Rust con egui. Reproduce **FLAC, MP3, M4A y Opus** mediante FFmpeg. Interfaz oscura, español e inglés, biblioteca por canciones/álbumes/artistas, playlists, favoritos, recientes, búsqueda, cola, aleatorio, repetición, volumen y letras.

![Biblioteca de canciones de ejemplo con los controles de reproducción de Wallfy](docs/screenshots/library.png)

## Ejecutar e instalar

### Windows 10 y 11 (x64)

Extrae el paquete portátil y abre `wallfy.exe`. El paquete incluye FFmpeg y la fuente Noto Sans JP. Mantén las carpetas `ffmpeg` y `fonts` junto al ejecutable. Wallfy guarda su configuración en `%APPDATA%\Wallfy`.

Para compilar desde Windows con Rust y una cadena de compilación configurada, ejecuta `cargo build --locked --release`. El programa busca FFmpeg, FFplay y FFprobe en la subcarpeta `ffmpeg` del ejecutable o en el PATH. El script `scripts/package-windows.py` genera el ZIP a partir del ejecutable, una distribución de FFmpeg con carpeta `bin` y una carpeta con `NotoSansJP.ttf` y `OFL.txt`.

### Linux

En Arch:

```sh
sudo pacman -S rust ffmpeg zenity fontconfig noto-fonts noto-fonts-cjk aubio
cargo run --release
```

`aubio` es opcional: permite estimar el BPM. Sin él se pueden usar las etiquetas BPM del archivo o introducir el tempo manualmente. Las fuentes Noto CJK aportan kanji, chino y coreano. La cobertura de otros caracteres depende de las fuentes instaladas; se pueden añadir TTF, OTF o TTC desde Ajustes.

Para instalar el ejecutable, el icono y el acceso del launcher **para tu usuario**:

```sh
./scripts/install.sh
```

El script también funciona desde VSCodium Flatpak: compila y ejecuta las herramientas en el host. No modifica la configuración de Hyprland/Caelestia ni necesita permisos de administrador. El launcher encontrará **Wallfy** a través de su archivo `.desktop`. Los archivos de audio pueden abrirse con Wallfy desde el gestor de archivos.

```sh
wallfy '/ruta/canción.flac'
wallfy '/ruta/uno.mp3' '/ruta/dos.opus'
wallfy --ajuste
wallfy --vista artistas
wallfy --help
```

Si `~/.local/bin` no está en tu PATH, usa `~/.local/bin/wallfy` o el launcher.

## Usar la biblioteca

- El icono de carpeta permite elegir la biblioteca inicial, que se recuerda al cerrar. El escaneo incluye subcarpetas y evita bucles de enlaces simbólicos. Actualizar vuelve a leer los cambios.
- Arrastra archivos de audio encima de la ventana: se añaden a la sesión, comienza el primero y los demás quedan en la cola. También funciona Ctrl+O.
- Las opciones de la izquierda son canciones, álbumes, artistas, playlists, favoritos y recientes. Los controles usan iconos y muestran una descripción al mantener el puntero encima.
- Clic en una canción reproduce; clic derecho abre las acciones de portada, marco, favoritos, créditos, cola y playlists.
- Cada artista tiene retrato circular, álbumes y canciones. Wallfy busca el retrato automáticamente en Deezer y, si encuentra un perfil relacionado, puede usar Wikimedia Commons. Guarda las fotos en la caché `retratos/` y da prioridad a las imágenes elegidas a mano. «Fuente de la foto» abre el perfil o la ficha de la imagen. Los nombres del panel de reproducción enlazan a estas páginas. Clic derecho permite cambiar el nombre mostrado, sin reescribir las etiquetas del archivo.
- Se separan créditos con `;`, `feat.`, `ft.`, `featuring`, ` & `, ` / ` y listas de tres o más nombres con comas. Los nombres ambiguos como `AC/DC` y `Tyler, The Creator` se conservan. «Editar artistas» permite corregir cualquier caso usando un nombre por punto y coma.
- La cola se abre a la derecha. Arrastra sus filas para reordenar, haz doble clic para reproducir una entrada o usa el menú contextual para quitarla o ponerla a continuación.
- Repetir alterna desactivado, toda la colección y una canción. Aleatorio recorre la selección sin repetir canciones dentro de una vuelta.
- Los botones de letra y cola alternan el contenido del panel derecho; los controles de reproducción siguen disponibles. No hay botón de detener.

Atajos: **Espacio** reproduce/pausa, **Ctrl+← / Ctrl+→** anterior/siguiente, **Ctrl+O** abre un archivo y **F2** abre Personalizar. En Linux, MPRIS integra las teclas multimedia y el reproductor del escritorio.

## Personalizar y mover

El engranaje abre **Ajustes**, una ventana dentro de Wallfy. **Personalizar** contiene el modo ajuste. Puedes cerrar esta ventana y seguir ajustando; la marca de verificación de la cabecera termina el ajuste. Los cambios se guardan automáticamente.

![Panel de personalización de Wallfy abierto sobre la biblioteca de álbumes con marcos Aero](docs/screenshots/customize.png)

### Ordenado

Arrastra tarjetas, iconos de navegación y controles dentro de su grupo para reordenarlos. Las celdas mantienen su espacio y no se superponen. Arrastra la cabecera de una sección al borde de otra para acoplarla arriba, abajo o a un lado; soltar en el centro intercambia las secciones. Arrastra las divisiones para cambiar sus proporciones.

El botón **+** añade una imagen o animación al panel elegido. Arrastra una decoración para cambiar su orden o su panel. Las decoraciones comparten una zona reservada con su propio scroll en cada panel.

### Libre / absoluto

Permite posiciones y tamaños individuales dentro de cada sección. Selecciona un elemento y arrastra su esquina inferior derecha para redimensionarlo. Los controles de una fila pueden salir de esa fila. Los elementos pueden superponerse en este modo.

Clic derecho en una cabecera → **Desacoplar panel** crea un panel flotante dentro de Wallfy; se mueve por su cabecera y se redimensiona por la esquina. Puedes volver a acoplarlo arrastrándolo a otra sección. Las decoraciones pueden colocarse en un panel o en el lienzo completo.

**Restaurar distribución** recupera una disposición accesible y conserva las imágenes. **Restaurar elemento** elimina la personalización del elemento seleccionado. Al volver a Ordenado, las decoraciones del lienzo pasan al panel de decoraciones. Las que ya pertenecen a un panel usan sus filas reservadas.

### Portada, marco e iconos

Son ajustes independientes:

- **Portada / retrato:** imagen de la canción, álbum, artista o playlist.
- **Marco exterior:** borde y cabecera de la tarjeta, con el título encima de la portada. Puedes elegir borde simple, **Aero / Windows 7** o una imagen/GIF/vídeo.
- **Icono / imagen:** reemplaza el dibujo de un control.

Los marcos multimedia se dividen en ocho piezas alrededor de un centro vacío. Incluso una imagen sin transparencia decora solamente el borde. Los deslizadores Izquierda/Arriba/Derecha/Abajo eligen qué proporción de la imagen original corresponde a cada borde. Puedes ajustar el ancho del marco, aplicarlo a una tarjeta o a toda la biblioteca. Los artistas usan un borde circular.

Se aceptan **JPG, PNG, WebP, GIF, MP4, WebM, MKV, MOV y M4V**. Las importaciones se copian a la configuración de Wallfy, para que sigan disponibles aunque muevas el original. El audio de los vídeos decorativos no se reproduce.

### Animaciones, barras y temas

En Ajustes → General puedes elegir:

- Español o English.
- Temas Obsidian, Violet, Ocean, Forest y Aero, o colores propios de fondo, paneles, textos y acento.
- Barra de progreso en línea tipo Spotify o barras decorativas. Ambas permiten buscar una posición; las barras son una representación visual, no un análisis espectral del audio.
- Sincronización al BPM y pulsos por vuelta de animación, también ajustables por elemento. Por ejemplo, a 120 BPM y cuatro pulsos por vuelta, un GIF completa una vuelta cada dos segundos. Al pausar se congela la animación sincronizada; al buscar sigue la posición de la canción.

El BPM se obtiene de una etiqueta, de una estimación de Aubio sobre hasta 90 segundos de audio, o del ajuste manual de la canción. Es una estimación de tempo constante: no crea un mapa de tempo variable. Sin BPM se conserva la duración original del medio. Las animaciones sin sincronización usan su propio reloj.

Para limitar consumo, las animaciones se muestrean a un máximo de **96 fotogramas, 24 fps y 256 píxeles por lado**, conservando la duración completa del bucle; las imágenes estáticas se reducen a 768 píxeles. La caché de imágenes decodificadas está limitada a 128 MiB y 64 medios. La decodificación se realiza fuera del hilo de la interfaz.

## Letras

Al abrir Letra, Wallfy busca primero un `.lrc` o `.txt` junto al audio. Si no existe, consulta [LRCLIB](https://lrclib.net). Las letras con tiempos desplazan el panel hasta la línea actual. Pulsa una línea para saltar a su momento. También se muestran letras sin tiempos y pistas instrumentales.

La consulta envía título, artista, álbum y duración, **nunca el audio**. Se realiza al abrir el panel, no durante el escaneo de toda la biblioteca. Los resultados se guardan para uso sin conexión, se respetan las respuestas de espera del servicio y la búsqueda se puede desactivar en Ajustes → Biblioteca. Que haya letra depende de los metadatos y del catálogo de LRCLIB.

## Configuración y código

Wallfy guarda `interfaz.json` en `${XDG_CONFIG_HOME:-~/.config}/wallfy` en Linux y en `%APPDATA%\Wallfy` en Windows. La misma carpeta contiene los medios importados en `imagenes/`, fuentes añadidas en `fonts/`, portadas extraídas en `caratulas/`, letras en `letras/` y estimaciones de tempo en `tempo-v2.json`. En Linux, la primera apertura lee la configuración anterior de `reproductor` si existe. Guardar usa un archivo temporal y luego lo renombra para proteger el diseño anterior.

Puedes mantener una configuración independiente para experimentar:

```sh
cargo run -- --config-dir /tmp/wallfy-prueba
```

La estructura es deliberadamente editable:

| Archivo | Responsabilidad |
| --- | --- |
| `src/audio.rs` | Procesos de reproducción, pausa, posición, volumen, cola y repetición |
| `src/library.rs` | Archivos, etiquetas, caché y créditos de artistas |
| `src/config.rs` | Preferencias JSON y migración |
| `src/layout.rs` | Árbol de paneles acoplados y reordenación |
| `src/ui/docking.rs`, `editor.rs` | Arrastre, tamaños y modos de distribución |
| `src/ui/views.rs`, `cards.rs`, `player.rs` | Biblioteca, tarjetas, reproducción, cola y letra |
| `src/ui/settings.rs`, `icons.rs` | Personalizar, temas, idioma e iconos vectoriales |
| `src/ui/art.rs` | Caché multimedia, animación y bordes con centro vacío |
| `src/analysis.rs`, `lyrics.rs` | Tempo y letras |
| `src/fonts.rs`, `desktop.rs` | Fuentes y MPRIS |

Validación:

```sh
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
```

Las pruebas de integración necesitan FFmpeg/ffplay y Aubio. La reproducción de prueba usa un dispositivo de audio ficticio. Las pruebas de letras no requieren acceso a internet. Para capturar la interfaz en una sesión gráfica sin registrar MPRIS:

```sh
wallfy --config-dir /tmp/wallfy-prueba --screenshot /tmp/wallfy.png
```

## Referencias

Se revisó el código de [Jeffser/Nocturne](https://github.com/Jeffser/Nocturne) en el commit `36363fbeb7770159cac15aed7f2a1f60f14cf78b`: [página de artista](https://github.com/Jeffser/Nocturne/blob/36363fbeb7770159cac15aed7f2a1f60f14cf78b/src/widgets/artist/page.py), [cola](https://github.com/Jeffser/Nocturne/blob/36363fbeb7770159cac15aed7f2a1f60f14cf78b/src/widgets/playing/queue_page.py) y [tratamiento de letras](https://github.com/Jeffser/Nocturne/blob/36363fbeb7770159cac15aed7f2a1f60f14cf78b/src/widgets/lyrics/helpers.py). Se tomaron como referencia las funciones y la navegación; esta implementación en Rust es propia y no copia su código.

Wallfy reproduce tu biblioteca local. No se conecta a cuentas de Spotify ni ofrece su catálogo de streaming.

### Ajustes de personalización y letras

Ajustes → General permite elegir la escala del 70, 80, 90, 100 o 120 %. En Personalizar puedes cambiar los textos de la interfaz, editar el título o subtítulo de una tarjeta, ajustar el tamaño del elemento seleccionado y guardar varios perfiles de diseño. En Ordenado, los tamaños se ajustan al espacio del panel y las decoraciones se pueden arrastrar entre paneles. En Libre, puedes ocultar elementos con Supr y recuperarlos en Personalizar. Supr borra decoraciones en ambos modos. Ctrl+Z deshace cambios de diseño durante la sesión.

En Letra, «Pegar enlace de LRCLIB» vincula una página de pista o un enlace de la API a la canción actual. El scroll sigue las letras que tienen marcas de tiempo. Rōmaji muestra una lectura automática del japonés y permite buscar por esa escritura. Puede elegir una lectura distinta para algunos kanji. En General, «Marcar pulso» estima el tempo a partir de cuatro o más pulsaciones. Los botones ½× y 2× corrigen estimaciones a mitad o doble velocidad.

Para generar el archivo que se puede copiar a un USB después de compilar:

```sh
./scripts/package-linux.sh
```

El paquete incluye las instrucciones y requisitos de ejecución del equipo de destino.

## Licencia

El código de Wallfy se distribuye bajo la [licencia MIT](LICENSE). Las dependencias, FFmpeg y Noto Sans JP conservan sus propias licencias.
