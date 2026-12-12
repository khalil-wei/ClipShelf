# ClipShelf

简体中文 · [English](README.en.md)

ClipShelf 是一款受 Paste 启发的 Windows 和 macOS 剪贴板工具。按快捷键就能找回复制过的文字和图片，直接粘贴到原来的光标位置。历史记录在本机加密保存，没有云同步。

## 下载 [v0.6.0](https://github.com/khalil-wei/ClipShelf/releases/tag/v0.6.0)

| 系统 | 安装包 | 默认唤起快捷键 |
| --- | --- | --- |
| Windows x64，需 WebView2 | [下载 ZIP](https://github.com/khalil-wei/ClipShelf/releases/download/v0.6.0/ClipShelf_0.6.0_x64-setup.zip) | `Ctrl+Shift+V` |
| macOS 12.3 及以上，Apple Silicon（M 系列） | [下载 DMG](https://github.com/khalil-wei/ClipShelf/releases/download/v0.6.0/ClipShelf_0.6.0_aarch64.dmg) · [SHA-256](https://github.com/khalil-wei/ClipShelf/releases/download/v0.6.0/ClipShelf_0.6.0_aarch64.dmg.sha256) | `⌘⇧V` |

[查看所有版本](https://github.com/khalil-wei/ClipShelf/releases)

## 界面预览

### macOS · 浅色与深色模式

![macOS · 浅色模式下的剪贴板历史，展示文字、图片、颜色、代码和链接](docs/images/clipshelf-macos-light.jpg)

![macOS · 深色模式下的时间线，卡片显示复制时间和来源应用](docs/images/clipshelf-macos-dark.jpg)

### Windows

![Windows 版剪贴板历史面板，含搜索、收藏分组和内容卡片](docs/images/clipshelf-history.png)

![Windows 版快速预览，显示片段全文](docs/images/clipshelf-preview.png)

## 安装与更新

### Windows

解压 ZIP，运行安装程序。从 0.5.9 或更早版本升级时，先从系统托盘退出旧版，再手动安装一次 0.6.0 或更新版本。之后可在「偏好设置 → 关于与更新」检查并安装更新。

### macOS

打开 DMG，将 ClipShelf 拖入「应用程序」，再从那里启动。更新时先从菜单栏退出 ClipShelf，再用新版替换。

> 此版本使用临时签名，未经 Apple 公证。macOS 可能阻止首次打开，更新后可能需要重新授权。

如需自动粘贴，点击面板底部的「开启自动粘贴…」，在「系统设置 → 隐私与安全性 → 辅助功能」中允许 ClipShelf。如果开关已打开但仍提示授权，点击「已授权？重启生效」。未授权时，双击卡片会复制内容并返回原应用，再按 `⌘V` 即可粘贴。

## 开始使用

1. 启动 ClipShelf 后，复制一段文字或一张图片。
2. 在目标应用的输入框中按上表的快捷键，输入关键词查找，或用方向键浏览。
3. 选中卡片后按 `Space` 预览，按 `Enter` 或双击粘贴。按 `Shift+Enter` 可以纯文本粘贴。

- **搜索与筛选**　按内容、类型、时间或来源应用查找。macOS 在剪贴板没有声明来源时会根据前台应用估计，后台复制时可能有偏差。没有来源的旧记录不显示应用名。
- **预览与编辑**　查看长文本或图片，编辑文本、重命名片段。代码、链接和颜色有各自的预览。
- **收藏与分组**　收藏常用片段，按用途分组。
- **顺序粘贴**　将多个片段加入队列，按顺序逐条粘贴。

## 从源码运行

Windows 和 macOS 共用 [Rust/Tauri 工程](rust/)。先安装 Node.js、npm 和 Rust，再准备对应平台的工具。

- **Windows** 需要 Rust GNU 工具链、MinGW-w64 和 WebView2。如果 MinGW-w64 不在项目同级的 `tools/mingw64/bin`，将 `CLIPSHELF_MINGW_BIN` 设为实际的 `bin` 路径。
- **macOS** 需要 Xcode 命令行工具和 `aarch64-apple-darwin` Rust 目标。

```sh
cd rust
npm ci
npm run dev
```

在 `rust/` 运行 `npm test` 执行测试，运行 `npm run build` 构建安装包。另见 [macOS 安装和使用验证记录](docs/validation-macos-0.6.0.md)。

欢迎在 [Issues](https://github.com/khalil-wei/ClipShelf/issues) 反馈问题，或查看[贡献指南](CONTRIBUTING.md)。项目采用 [MIT 许可证](LICENSE)。
