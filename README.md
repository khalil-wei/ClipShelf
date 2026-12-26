<p align="center">
  <img src="rust/src-tauri/icons/256x256.png" width="92" alt="">
</p>
<h1 align="center">ClipShelf</h1>
<p align="center">
  <strong>找回复制过的文字和图片，粘贴到光标所在处。</strong><br>
  历史记录在本机加密保存，不做云同步。
</p>

<p align="center">
  <a href="https://github.com/khalil-wei/ClipShelf/releases/download/v0.6.2/ClipShelf_0.6.2_x64-setup.zip"><img src="docs/images/download-windows.svg" width="196" alt="下载 Windows x64 ZIP"></a>
  &nbsp;
  <a href="https://github.com/khalil-wei/ClipShelf/releases/download/v0.6.2/ClipShelf_0.6.2_aarch64.dmg"><img src="docs/images/download-macos.svg" width="196" alt="下载 macOS Apple Silicon DMG"></a>
</p>

<p align="center">
  <a href="https://github.com/khalil-wei/ClipShelf/releases/tag/v0.6.2">v0.6.2</a> ·
  <a href="https://github.com/khalil-wei/ClipShelf/releases">所有版本</a> ·
  <a href="https://github.com/khalil-wei/ClipShelf/releases/download/v0.6.2/SHA256SUMS.txt">SHA-256</a> ·
  <a href="README.en.md">English</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/clipshelf-macos-dark.jpg">
  <img src="docs/images/clipshelf-macos-light.jpg" width="100%" alt="ClipShelf 在 macOS 上展示文字、图片、颜色、代码和链接的来源应用">
</picture>

<details>
<summary>查看更多截图 · Windows 历史与预览、macOS 双主题</summary>

**Windows**

![Windows 版剪贴板历史面板，含搜索、收藏分组和内容卡片](docs/images/clipshelf-history.png)

![Windows 版快速预览，显示片段全文](docs/images/clipshelf-preview.png)

**macOS** · [浅色](docs/images/clipshelf-macos-light.jpg) · [深色](docs/images/clipshelf-macos-dark.jpg)

</details>

## 快速上手

启动 ClipShelf，复制一段文字或一张图片。在要粘贴的位置点一下，按快捷键打开历史，输入关键词查找。

| 操作 | Windows | macOS |
| --- | --- | --- |
| 打开历史 | <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd> | <kbd>⌘</kbd> <kbd>⇧</kbd> <kbd>V</kbd> |
| 搜索 | <kbd>Ctrl</kbd> + <kbd>F</kbd> | <kbd>⌘</kbd> <kbd>F</kbd> |
| 快速粘贴前 9 项 | <kbd>Ctrl</kbd> + <kbd>1–9</kbd> | <kbd>⌘</kbd> <kbd>1–9</kbd> |

用方向键选中卡片，按 <kbd>Space</kbd> 预览，按 <kbd>Enter</kbd> 或双击粘贴。只想要文字时，按 <kbd>Shift</kbd> + <kbd>Enter</kbd> 去掉格式。

搜索时，正文匹配的记录排在最前，其次是标题，最后是来源应用。同一优先级保留原有顺序。卡片会高亮关键词并显示附近的正文。如果只有应用名匹配，卡片会标注「仅来源匹配」。

## 安装与更新

**Windows** · x64 · WebView2

解压 ZIP，运行安装程序。从 0.5.9 或更早版本升级时，先从系统托盘退出旧版，再手动安装一次 0.6.0 或更新版本。之后可在「偏好设置 → 关于与更新」检查并安装更新。

**macOS** · Apple Silicon · macOS 12.3+

打开 DMG，将 ClipShelf 拖入「应用程序」，再从那里启动。

- **登录启动**　在「偏好设置」中开启「登录 macOS 时启动」并保存。下次登录时，ClipShelf 会驻留菜单栏，不弹出面板。
- **检查更新**　从 0.6.2 起，打开「偏好设置 → 关于」，点击「检查更新」。有新版时，点击「下载 DMG」在浏览器中下载。使用旧版时，可直接从本页顶部下载。
- **安装新版**　从菜单栏退出 ClipShelf，打开下载的 DMG，将 ClipShelf 拖入「应用程序」并选择「替换」，再重新打开。

> 使用临时签名的 macOS 安装包未经 Apple 公证，更新后可能需要重新授予辅助功能权限。从临时签名版切换到 Developer ID 签名版时，也需要重新授权一次。

如需自动粘贴，点击面板底部的「开启自动粘贴…」，在「系统设置 → 隐私与安全性 → 辅助功能」中允许 ClipShelf。如果开关已打开，重启后仍提示授权，请移除旧的 ClipShelf 条目，重新添加「应用程序」中的 ClipShelf 并重启。未授权时，双击卡片会复制内容并返回原应用，再按 `⌘V` 即可粘贴。

## 整理剪贴板

- **找回片段**　按内容、类型、时间或来源应用筛选，预览代码、链接和颜色。
- **保留常用内容**　编辑文字，给片段起名，再收藏或拖进分组。
- **连续粘贴**　多选片段加入队列，按顺序逐条粘贴。

<details>
<summary>为什么有的卡片没有来源，或来源不准确？</summary>

macOS 优先读取剪贴板声明的来源，否则根据复制时的前台应用估计。后台复制时可能有偏差。旧记录没有保存来源时，卡片不显示应用名。

</details>

<details>
<summary>从源码运行与构建</summary>

Windows 和 macOS 共用 [Rust/Tauri 工程](rust/)。先安装 Node.js、npm 和 Rust，再准备对应平台的工具。

- **Windows** 需要 Rust GNU 工具链、MinGW-w64 和 WebView2。如果 MinGW-w64 不在项目同级的 `tools/mingw64/bin`，将 `CLIPSHELF_MINGW_BIN` 设为实际的 `bin` 路径。
- **macOS** 需要 Xcode 命令行工具和 `aarch64-apple-darwin` Rust 目标。

```sh
cd rust
npm ci
npm run dev
```

在 `rust/` 运行 `npm test` 执行测试，运行 `npm run build` 构建安装包。另见 [macOS 安装和使用验证记录](docs/validation-macos-0.6.0.md)。

</details>

---

<p align="center">
  <a href="https://github.com/khalil-wei/ClipShelf/issues">反馈问题</a> ·
  <a href="CONTRIBUTING.md">贡献指南</a> ·
  <a href="LICENSE">MIT 许可证</a>
</p>
