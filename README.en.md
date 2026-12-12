# ClipShelf

[简体中文](README.md) · English

ClipShelf is a Paste-inspired clipboard manager for Windows and macOS. Find text or images you copied earlier and paste them at the original cursor position. History stays encrypted on your device, with no cloud sync.

## Download [v0.6.0](https://github.com/khalil-wei/ClipShelf/releases/tag/v0.6.0)

| Platform | Installer | Default shortcut |
| --- | --- | --- |
| Windows x64 with WebView2 | [Download ZIP](https://github.com/khalil-wei/ClipShelf/releases/download/v0.6.0/ClipShelf_0.6.0_x64-setup.zip) | `Ctrl+Shift+V` |
| macOS 12.3 or later on Apple Silicon (M series) | [Download DMG](https://github.com/khalil-wei/ClipShelf/releases/download/v0.6.0/ClipShelf_0.6.0_aarch64.dmg) · [SHA-256](https://github.com/khalil-wei/ClipShelf/releases/download/v0.6.0/ClipShelf_0.6.0_aarch64.dmg.sha256) | `⌘⇧V` |

[View all releases](https://github.com/khalil-wei/ClipShelf/releases)

## Screenshots

### macOS · Light and dark modes

![macOS · Light mode with text, image, color, code, and link cards](docs/images/clipshelf-macos-light.jpg)

![macOS · Dark timeline with copy times and source apps](docs/images/clipshelf-macos-dark.jpg)

### Windows

![Windows history panel with search, groups, and clipboard cards](docs/images/clipshelf-history.png)

![Windows quick preview showing an item's full text before pasting](docs/images/clipshelf-preview.png)

## Installation and updates

### Windows

Extract the ZIP and run the installer. If you are upgrading from 0.5.9 or earlier, quit ClipShelf from the system tray and install 0.6.0 or later manually once. After that, check for and install updates in **Preferences → About and Updates**.

### macOS

Open the DMG, drag ClipShelf into Applications, and launch it from there. To update, quit ClipShelf from the menu bar before replacing the app.

> This build uses an ad hoc signature and has not been notarized by Apple. macOS may block the first launch. You may need to grant permission again after an update.

To enable automatic paste, click **开启自动粘贴…** at the bottom of the panel and allow ClipShelf in **System Settings → Privacy & Security → Accessibility**. If the switch is already on and the prompt persists, click **已授权？重启生效** to restart ClipShelf. Without permission, double-clicking a card copies the item and returns you to the original app. Press `⌘V` to paste.

## Quick start

1. Launch ClipShelf and copy some text or an image.
2. Focus the destination text field and press the shortcut above. Type to search or use the arrow keys to browse.
3. Select a card and press `Space` to preview it. Press `Enter` or double-click to paste. Use `Shift+Enter` to paste as plain text.

- **Search and filter** by content, type, time, or source app. When the clipboard provides no source, ClipShelf on macOS estimates it from the foreground app. Background copies can be misattributed. Older items without a source show no app label.
- **Preview and edit** long text, inspect images, and rename items. Code, links, and colors have dedicated previews.
- **Save favorites** and organize frequently used items into groups.
- **Queue items** and paste them one at a time in order.

## Run from source

Both platforms share the [Rust/Tauri project](rust/). Install Node.js, npm, Rust, and the tools for your platform.

- **Windows** requires the Rust GNU toolchain, MinGW-w64, and WebView2. If MinGW-w64 is outside the sibling `tools/mingw64/bin` directory, set `CLIPSHELF_MINGW_BIN` to its `bin` path.
- **macOS** requires Xcode Command Line Tools and the `aarch64-apple-darwin` Rust target.

```sh
cd rust
npm ci
npm run dev
```

Run `npm test` from `rust/` to run the tests or `npm run build` to build the installer. See the [macOS validation notes (Chinese)](docs/validation-macos-0.6.0.md).

Report bugs on [GitHub Issues](https://github.com/khalil-wei/ClipShelf/issues) or see the [contribution guide](CONTRIBUTING.md). ClipShelf is available under the [MIT license](LICENSE).
