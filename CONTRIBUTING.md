# Contributing to ClipShelf

Thanks for helping improve ClipShelf.

## Report an issue

Use GitHub Issues for reproducible bugs and feature requests. Include your Windows version, ClipShelf version, steps to reproduce, and the result you expected. Do not attach clipboard contents, screenshots with private data, history files, or credentials.

## Make a change

1. Fork the repository and create a branch for your change.
2. Keep changes focused and explain user-visible behavior in the pull request.
3. Run `npm ci` and `npm test` on Windows.
4. For changes to native clipboard or paste handling, run `npm run verify:clipboard` and `npm run verify:paste` on an interactive Windows desktop. The paste check currently requires a foreground-capable session.
5. Open a pull request with a short summary and the checks you ran.

## Publish the macOS DMG

Publish or locate the shared `vX.Y.Z` release, then push `macos-vX.Y.Z` from a commit with this workflow and the matching version in `rust/src-tauri/tauri.conf.json`. To replace the macOS assets on an existing release, push an unused `macos-vX.Y.Z-rN` tag. Actions attaches the DMG and SHA-256 checksum to that release.

The default `ad-hoc` mode uses a temporary signature and requires no Apple account or CI secrets. macOS may ask users to grant Accessibility access again after an update. If the old ClipShelf entry is enabled while the app still asks for access, remove the entry and add the app from Applications again.

### Developer ID signing and notarization

To publish with Developer ID, use an enrolled Apple Developer Program team. The Account Holder can create a [Developer ID Application certificate](https://developer.apple.com/help/account/certificates/create-developer-id-certificates/). Export the certificate and its private key together as a password-protected `.p12` from Keychain Access. For notarization, create a [Team API Key](https://developer.apple.com/help/app-store-connect/get-started/app-store-connect-api/) with the Developer role in App Store Connect under **Users and Access → Integrations → Team Keys**. Use the same Apple team for signing and notarization.

In the GitHub repository, open **Settings → Secrets and variables → Actions** and add these repository settings.

| Name | Type | Value |
| --- | --- | --- |
| `APPLE_CERTIFICATE` | Secret | Base64-encoded `.p12`, including the private key. |
| `APPLE_CERTIFICATE_PASSWORD` | Secret | Password chosen when exporting the `.p12`. |
| `APPLE_API_PRIVATE_KEY` | Secret | Complete contents of the downloaded `AuthKey_….p8` file. |
| `APPLE_SIGNING_IDENTITY` | Variable | Full name from `security find-identity -v -p codesigning`, in the form `Developer ID Application: Name (TEAMID)`. |
| `APPLE_API_KEY` | Variable | Key ID for the Team API Key. |
| `APPLE_API_ISSUER` | Variable | Issuer ID shown in App Store Connect. |
| `MACOS_RELEASE_SIGNING` | Variable | Set to `developer-id` once all six Apple settings are configured. |

With the authenticated GitHub CLI, you can upload both files directly from the repository directory.

```sh
openssl base64 -A -in /path/to/DeveloperIDApplication.p12 | gh secret set APPLE_CERTIFICATE
gh secret set APPLE_API_PRIVATE_KEY < /path/to/AuthKey_KEYID.p8
```

In `developer-id` mode, Actions verifies the Developer ID signatures and the notarization tickets for both the app and disk image before uploading. Keep the same Apple Team ID and `io.github.clipshelf.desktop` bundle identifier across releases.

After the first signed release, install it in Applications and grant ClipShelf Accessibility access once. Upgrade to the next build signed by the same team without changing the grant and test automatic paste in TextEdit.

## Project boundaries

ClipShelf is a local-first project. Do not add cloud transmission, telemetry, or clipboard-content logging without prior discussion in an issue. Never commit user clipboard history, test output containing personal information, build output, or reverse-engineering evidence bundles.
