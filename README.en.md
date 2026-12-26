<p align="center">
  <img src="rust/src-tauri/icons/256x256.png" width="92" alt="">
</p>
<h1 align="center">ClipShelf</h1>
<p align="center">
  <strong>Find text and images you copied earlier. Paste them right at your cursor.</strong><br>
  Your history stays encrypted on your device, with no cloud sync.
</p>

<p align="center">
  <a href="https://github.com/khalil-wei/ClipShelf/releases/download/v0.6.2/ClipShelf_0.6.2_x64-setup.zip"><img src="docs/images/download-windows.svg" width="196" alt="Download Windows x64 ZIP"></a>
  &nbsp;
  <a href="https://github.com/khalil-wei/ClipShelf/releases/download/v0.6.2/ClipShelf_0.6.2_aarch64.dmg"><img src="docs/images/download-macos.svg" width="196" alt="Download macOS Apple Silicon DMG"></a>
</p>

<p align="center">
  <a href="https://github.com/khalil-wei/ClipShelf/releases/tag/v0.6.2">v0.6.2</a> ·
  <a href="https://github.com/khalil-wei/ClipShelf/releases">All releases</a> ·
  <a href="https://github.com/khalil-wei/ClipShelf/releases/download/v0.6.2/SHA256SUMS.txt">SHA-256</a> ·
  <a href="README.md">简体中文</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/clipshelf-macos-dark.jpg">
  <img src="docs/images/clipshelf-macos-light.jpg" width="100%" alt="ClipShelf on macOS showing text, images, colors, code, links and their source apps">
</picture>

<details>
<summary>More screenshots · Windows history and preview, both macOS themes</summary>

**Windows**

![Windows history panel with search, groups, and clipboard cards](docs/images/clipshelf-history.png)

![Windows quick preview showing an item's full text before pasting](docs/images/clipshelf-preview.png)

**macOS** · [Light](docs/images/clipshelf-macos-light.jpg) · [Dark](docs/images/clipshelf-macos-dark.jpg)

</details>

## Quick start

Launch ClipShelf and copy text or an image. Click where you want to paste, open your history, and type to search.

| Action | Windows | macOS |
| --- | --- | --- |
| Open history | <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>V</kbd> | <kbd>⌘</kbd> <kbd>⇧</kbd> <kbd>V</kbd> |
| Search | <kbd>Ctrl</kbd> + <kbd>F</kbd> | <kbd>⌘</kbd> <kbd>F</kbd> |
| Paste one of the first nine items | <kbd>Ctrl</kbd> + <kbd>1–9</kbd> | <kbd>⌘</kbd> <kbd>1–9</kbd> |

Select a card with the arrow keys. Press <kbd>Space</kbd> to preview it, then press <kbd>Enter</kbd> or double-click to paste. Use <kbd>Shift</kbd> + <kbd>Enter</kbd> for plain text.

Search results show matches in the clip text first, followed by title matches and then source app matches. Items keep their original order within each group. Cards highlight your keywords and show the surrounding text. The label **仅来源匹配** means only the source app name matched.

## Installation and updates

**Windows** · x64 · WebView2

Extract the ZIP and run the installer. If you are upgrading from 0.5.9 or earlier, quit ClipShelf from the system tray and install 0.6.0 or later manually once. After that, check for and install updates in **Preferences → About and Updates**.

**macOS** · Apple Silicon · macOS 12.3+

Open the DMG, drag ClipShelf into Applications, and launch it from there.

- **Start at login.** In Preferences, turn on **登录 macOS 时启动** and save. At your next login, ClipShelf will appear in the menu bar without opening the panel.
- **Check for updates.** In version 0.6.2 or later, open **Preferences → About** and click **检查更新**. If an update is available, click **下载 DMG** to download it in your browser. On earlier versions, use the download button at the top of this page.
- **Install the update.** Quit ClipShelf from the menu bar, open the new DMG, drag ClipShelf into Applications, and choose **Replace**. Then reopen ClipShelf.

> macOS packages with an ad hoc signature are distributed without Apple notarization. An update may require a new Accessibility grant, including the first upgrade to a Developer ID build.

To enable automatic paste, click **开启自动粘贴…** at the bottom of the panel and allow ClipShelf in **System Settings → Privacy & Security → Accessibility**. If the switch is already on and the prompt persists after restarting, remove the old ClipShelf entry, add ClipShelf from Applications, and restart it again. Without permission, double-clicking a card copies the item and returns you to the original app. Press `⌘V` to paste.

## Organize your clipboard

- **Find a clip** by content, type, time, or source app. Preview code, links, and colors.
- **Keep favorites handy.** Edit text, rename clips, and star them or drag them into groups.
- **Paste in sequence.** Select several clips and queue them to paste one at a time.

<details>
<summary>Why is a source app missing or incorrect?</summary>

On macOS, ClipShelf uses the source declared on the clipboard when available. Otherwise it estimates the source from the foreground app, so background copies can be misattributed. Older items without source data have no app label.

</details>

<details>
<summary>Run and build from source</summary>

Both platforms share the [Rust/Tauri project](rust/). Install Node.js, npm, Rust, and the tools for your platform.

- **Windows** requires the Rust GNU toolchain, MinGW-w64, and WebView2. If MinGW-w64 is outside the sibling `tools/mingw64/bin` directory, set `CLIPSHELF_MINGW_BIN` to its `bin` path.
- **macOS** requires Xcode Command Line Tools and the `aarch64-apple-darwin` Rust target.

```sh
cd rust
npm ci
npm run dev
```

Run `npm test` from `rust/` to run the tests or `npm run build` to build the installer. See the [macOS validation notes (Chinese)](docs/validation-macos-0.6.0.md).

</details>

---

<p align="center">
  <a href="https://github.com/khalil-wei/ClipShelf/issues">Report an issue</a> ·
  <a href="CONTRIBUTING.md">Contributing</a> ·
  <a href="LICENSE">MIT license</a>
</p>
