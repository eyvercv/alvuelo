<p align="center">
  <img src="./.github/banner-en.png" alt="Alvuelo" width="100%">
</p>

<p align="center">
  <b>You speak and it’s already written.</b><br>
  <i>Voice dictation for Windows. Press a key, speak, and the text lands wherever your cursor is. It all happens on your computer.</i><br>
  <sub>Version 1.2.0 · <a href="https://github.com/eyvercv/alvuelo/releases/latest/download/alvuelo-setup.exe">Download</a> · <a href="https://eyver.my/alvuelo/">Web</a> · <a href="https://github.com/eyvercv/alvuelo">Star it</a></sub>
</p>

<p align="center">
  <a href="#what-it-does">What it does</a> ·
  <a href="#brand">Brand</a> ·
  <a href="#technology">Technology</a> ·
  <a href="#install">Install</a>
</p>

<p align="center"><sub>English · <a href="README-ES.md">Español</a> · <a href="README-ZH.md">中文</a></sub></p>

<p align="center">
  <img src="./docs/imagenes/portada-en.png" alt="The Alvuelo window and the card shown while dictating" width="900">
</p>

## What it does

Alvuelo turns your voice into text in any Windows program. It transcribes **while you speak** and pastes the result when you let go of the key. There is no server, account or analytics: the speech model lives on your disk.

### Speed

| Moment | Measured time |
| --- | --- |
| Opening the microphone when you press the key | 76–86 ms |
| Loading the model the first time | 0.6–0.7 s |
| From letting go of the key to the text, with about 11 s of speech | 165, 304 and 320 ms |
| The same for the first sentence after loading the model (7.3 s of speech) | 0.63 s |

Measured on 17 December 2026 on a laptop with an Intel Core i5-1035G1, 32 GB of memory and no dedicated graphics card, running the Nemotron Streaming model on the processor. These are a few takes on one computer: yours may differ. Models that don’t transcribe live start when you let go of the key and take longer.

### Use

- **Dictate**: `Ctrl + Space`. Hold it while you speak, or tap once to start and again to stop. `Esc` cancels.
- **On screen** the border reacts to your voice. In **Advanced → Overlay → Live**, provisional words appear in red and change color when confirmed. A check marks a successful paste.
- **Nemotron Streaming 3.5** shows words while you speak. Live view prepares the model on launch unless you unload it immediately. To measure latency on a mono 16 kHz 16-bit WAV, run `alvuelo.exe --transcribe-file voice.wav --live --json`. The time to first text includes leading silence and excludes model loading.
- **Parakeet Ultra** offers periodic previews in Live view with long-form chunking enabled. It uses up to four recent seconds and adapts the update rate to the processing time. The final text uses the entire recording.
- **History**: keeps text and audio so you can copy, play or transcribe again. It can be limited or cleared automatically.
- **Files**: drop an audio file on the window to transcribe it.
- **Your words**: add names and terms so they are spelled correctly. It can also remove filler words.
- **Translate to English**, with the models that support it.
- **AI clean-up** (off by default): sends the text to the provider you set up to correct it. It is the only feature that takes your text off the computer.
- **29 interface languages**, in light and dark.

### Models

The catalogue has 78 speech models. Alvuelo recommends by your languages and computer, and shows the size and speed of each one before you download it. With 16 Spanish test sentences on the computer above:

| Model | Wait after letting go | Errors |
| --- | --- | --- |
| Nemotron Streaming 3.5 (live) | 268 ms | 2.4% |
| Canary | 584 ms | 2.9% |
| Cohere Transcribe | 1149 ms | 1.7% |

Each model has its own licence, shown on its card. They are downloaded once from Hugging Face; after that you don’t need the internet.

### Command line

```
alvuelo.exe --toggle-transcription       start or stop a dictation
alvuelo.exe --transcribe-file voice.wav  transcribe a WAV (16 kHz, mono) and exit
alvuelo.exe --list-models --json         available models
alvuelo.exe --help                       everything else
```

### Limits

- 64-bit Windows 10 and 11 only.
- In Arabic and Hebrew, the main window does not lay text out right to left yet. The dictation card does.
- The installer has no paid signature, so Windows may warn you when you open it.
- The installer is in Spanish and English.

## Brand

<p align="center">
  <a href="./marca/video/alvuelo-en.mp4"><img src="./marca/video/alvuelo-en.webp" alt="Watch the video" width="900"></a>
  <br><a href="./marca/video/alvuelo-en.mp4">▶ Watch the video</a>
</p>

**Alvuelo** comes from the Spanish “coger al vuelo”: to catch something the moment it is said. The symbol is a pair of quotation marks made of two wings: voice turning into text.

- **Files**: [logo and symbol](./marca/logo), [tokens](./marca/tokens) (CSS, SCSS, DTCG, Tailwind) and [brand guidelines in PDF](./marca/manual/alvuelo-guidelines.pdf).
- **Colour**: red `#BF2508` for the symbol and main button, wine `#4A0F2A` for the small wing, ink `#251815`, paper `#F5F2F2`. In dark mode, background `#170C0A` and red `#F9674D`.
- **Type**: Gabarito for titles and Hanken Grotesk for everything else.
- **Motion**: the wings beat their way in and settle without bouncing. Everything follows the Windows reduced-motion setting.

## Technology

| Layer | Choice |
| --- | --- |
| App | Rust. Interface in egui, with no embedded browser |
| Dictation card | its own Windows window, drawn with Direct2D and DirectWrite |
| Tray, shortcuts and start with Windows | Tauri, used only as a host |
| Transcription | ggml on the processor or, through Vulkan, on the graphics card |
| Installer | Rust and egui, per user and without administrator rights; it also updates and uninstalls |
| Tests | `cargo pruebas` |

| Folder | Contents |
| --- | --- |
| `app/` | the application; `src/ui/` is the window and `src/overlay.rs` the card |
| `instalador/` | the installer, updater and uninstaller |
| `i18n/` | the texts in 29 languages |
| `herramientas/` | packaging and licence notices |
| `marca/` | logo, tokens, guidelines and the video source |
| `docs/` | the [website](https://eyver.my/alvuelo/) and images |

### Build

You need Rust, the Visual Studio 2022 Build Tools, CMake and the [Vulkan SDK](https://vulkan.lunarg.com/), with `VULKAN_SDK` in the environment and its `Lib` folder in `LIB`. To bundle the Visual C++ libraries in the installer, point `ALVUELO_VC_REDIST_DIRS` at their folders.

Keep the same Cargo target directory on an SSD for repeat builds. All three commands share the incremental `rapido` profile. The first build still compiles C++ and Vulkan. For LTO, run `bash herramientas/empaquetar.sh release`.

```
cargo rapido
cargo pruebas
bash herramientas/empaquetar.sh     # writes dist/alvuelo-setup.exe
```

## Install

1. Download [`alvuelo-setup.exe`](https://github.com/eyvercv/alvuelo/releases/latest/download/alvuelo-setup.exe) and open it. If Windows warns you, choose “More info”, then “Run anyway”.
2. Choose your languages and a model. The recommended one is already selected.
3. Put the cursor where you want to write and press `Ctrl + Space`.

It installs to `%LOCALAPPDATA%\Programs\Alvuelo`. To remove it, use Windows **Settings → Apps**: you can also delete your settings and recordings. Models stay in the Hugging Face folder, which other apps share.

## Licence

Made by **eyvercv** ([@eyvercv](https://github.com/eyvercv)). Code under the [MIT licence](LICENSE). It includes open-source components under their own licences, collected in [`LICENCIAS-TERCEROS.txt`](LICENCIAS-TERCEROS.txt). Gabarito and Hanken Grotesk are open fonts (SIL OFL).
