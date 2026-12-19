<p align="center">
  <img src="./.github/banner-zh.png" alt="Alvuelo" width="100%">
</p>

<p align="center">
  <b>话音刚落，文字已成。</b><br>
  <i>Windows 语音听写工具。按下按键，开口说话，文字就出现在光标处。一切都在你的电脑上完成。</i><br>
  <sub>版本 1.2.0 · <a href="https://github.com/eyvercv/alvuelo/releases/latest/download/alvuelo-setup.exe">下载</a> · <a href="https://eyver.my/alvuelo/">Web</a> · <a href="https://github.com/eyvercv/alvuelo">点个星标</a></sub>
</p>

<p align="center">
  <a href="#功能">功能</a> ·
  <a href="#品牌">品牌</a> ·
  <a href="#技术">技术</a> ·
  <a href="#安装">安装</a>
</p>

<p align="center"><sub><a href="README.md">English</a> · <a href="README-ES.md">Español</a> · 中文</sub></p>

<p align="center">
  <img src="./docs/imagenes/portada-zh.png" alt="Alvuelo 窗口和听写时显示的卡片" width="900">
</p>

## 功能

Alvuelo 可在任何 Windows 程序里把你的声音变成文字。它**边听边转写**，松开按键就粘贴结果。没有服务器，不需要账号，也没有统计分析：语音模型就在你的硬盘上。

### 速度

| 环节 | 实测时间 |
| --- | --- |
| 按下按键到麦克风打开 | 76–86 毫秒 |
| 首次加载模型 | 0.6–0.7 秒 |
| 松开按键到出现文字（约 11 秒语音） | 165、304、320 毫秒 |
| 加载模型后的第一句（7.3 秒语音） | 0.63 秒 |

2026 年 12 月 17 日在一台 Intel Core i5-1035G1、32 GB 内存、无独立显卡的笔记本上测得，使用处理器运行 Nemotron Streaming 模型。这只是一台电脑上的少量测试，你的结果可能不同。不支持实时转写的模型要等松开按键后才开始，因此更慢。

### 使用

- **听写**：`Ctrl + 空格`。按住说话，或轻按一次开始、再按一次结束。`Esc` 取消。
- **屏幕提示**随音量变化。实时模式下，临时文字以红色显示，确认后恢复正常颜色。粘贴成功时会显示对勾。
- **Nemotron Streaming 3.5** 可在说话时显示文字。如果未选择立即卸载模型，实时视图将在启动时预加载模型。可用 `alvuelo.exe --transcribe-file voice.wav --live --json` 测量 16 kHz、16 位单声道 WAV 的延迟。首段文字的时间包含开头的静音，不包含模型加载时间。
- **Parakeet Ultra** 在实时视图和长音频分段均开启时提供定期预览，显示最近最多 4 秒的内容，并根据处理时间调整更新频率。最终结果使用完整录音。
- **历史记录**：保存文字和音频，可复制、播放或重新转写，也可限制数量或自动清除。
- **文件**：把音频文件拖到窗口里即可转写。
- **自定义词语**：添加人名和术语，让它写对。还可以去掉口头语。
- **翻译成英文**：适用于支持此功能的模型。
- **AI 润色**（默认关闭）：把文字发送给你设置的服务商进行修改。这是唯一会让文字离开电脑的功能。
- 界面支持 **29 种语言**，有浅色和深色。

### 模型

目录里有 78 个语音模型。Alvuelo 会根据你的语言和电脑给出推荐，并在下载前显示大小和速度。在上述电脑上用 16 句西班牙语测试：

| 模型 | 松开后的等待 | 错误率 |
| --- | --- | --- |
| Nemotron Streaming 3.5（实时） | 268 毫秒 | 2.4% |
| Canary | 584 毫秒 | 2.9% |
| Cohere Transcribe | 1149 毫秒 | 1.7% |

每个模型都有自己的许可证，显示在模型卡片上。模型只需从 Hugging Face 下载一次，之后无需联网。

### 命令行

```
alvuelo.exe --toggle-transcription       开始或结束听写
alvuelo.exe --transcribe-file voice.wav  转写 WAV（16 kHz 单声道）后退出
alvuelo.exe --list-models --json         列出可用模型
alvuelo.exe --help                       其他选项
```

### 限制

- 仅支持 64 位 Windows 10 和 11。
- 阿拉伯语和希伯来语下，主窗口暂不支持从右到左排版，听写卡片支持。
- 安装程序没有付费签名，打开时 Windows 可能会提示。
- 安装程序只有西班牙语和英语。

## 品牌

<p align="center">
  <a href="./marca/video/alvuelo-zh.mp4"><img src="./marca/video/alvuelo-zh.webp" alt="观看视频" width="900"></a>
  <br><a href="./marca/video/alvuelo-zh.mp4">▶ 观看视频</a>
</p>

**Alvuelo** 来自西班牙语“coger al vuelo”：话一出口就领会。标志是由两只翅膀组成的引号，象征声音变成文字。

- **文件**：[标志与符号](./marca/logo)、[设计变量](./marca/tokens)（CSS、SCSS、DTCG、Tailwind）和[品牌手册 PDF](./marca/manual/alvuelo-guidelines.pdf)。
- **颜色**：红色 `#BF2508` 用于符号和主按钮，酒红 `#4A0F2A` 用于小翅膀，墨色 `#251815`，纸色 `#F5F2F2`。深色模式背景 `#170C0A`，红色 `#F9674D`。
- **字体**：标题用 Gabarito，其余用 Hanken Grotesk。
- **动效**：翅膀扇动入场，平稳落定，不回弹。全部遵循 Windows 的减少动画设置。

## 技术

| 层 | 选择 |
| --- | --- |
| 应用 | Rust，界面用 egui，不内嵌浏览器 |
| 听写卡片 | 独立的 Windows 窗口，用 Direct2D 和 DirectWrite 绘制 |
| 托盘、快捷键、开机启动 | Tauri，仅作宿主 |
| 转写 | ggml，使用处理器，或通过 Vulkan 使用显卡 |
| 安装程序 | Rust 和 egui，按用户安装，无需管理员权限；也负责更新和卸载 |
| 测试 | `cargo pruebas` |

### 编译

需要 Rust、Visual Studio 2022 Build Tools、CMake 和 [Vulkan SDK](https://vulkan.lunarg.com/)，环境变量 `VULKAN_SDK` 要设置好，并把它的 `Lib` 文件夹加入 `LIB`。若要在安装程序中附带 Visual C++ 库，请让 `ALVUELO_VC_REDIST_DIRS` 指向相应文件夹。

在 SSD 上保留同一 Cargo 目标目录。以下三个命令共用增量编译配置 `rapido`。首次仍需编译 C++ 和 Vulkan。如需 LTO，请运行 `bash herramientas/empaquetar.sh release`。

```
cargo rapido
cargo pruebas
bash herramientas/empaquetar.sh     # 生成 dist/alvuelo-setup.exe
```

## 安装

1. 下载并打开 [`alvuelo-setup.exe`](https://github.com/eyvercv/alvuelo/releases/latest/download/alvuelo-setup.exe)。如果 Windows 提示，请选择“更多信息”，再选“仍要运行”。
2. 选择你的语言和一个模型，推荐的模型已经选好。
3. 把光标放在要输入的地方，按 `Ctrl + 空格`。

程序安装在 `%LOCALAPPDATA%\Programs\Alvuelo`。要卸载，请打开 Windows 的**设置 → 应用**，可以选择同时删除设置和录音。模型会留在与其他应用共用的 Hugging Face 文件夹里。

## 许可证

作者 **eyvercv**（[@eyvercv](https://github.com/eyvercv)）。代码采用 [MIT 许可证](LICENSE)。内含的开源组件各有许可证，汇总在 [`LICENCIAS-TERCEROS.txt`](LICENCIAS-TERCEROS.txt)。Gabarito 和 Hanken Grotesk 是开放字体（SIL OFL）。
