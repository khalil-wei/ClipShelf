#!/usr/bin/env bash
set -euo pipefail

tag=${GITHUB_REF_NAME:-}
if [[ ! "$tag" =~ ^macos-v([0-9]+\.[0-9]+\.[0-9]+)(-r[1-9][0-9]*)?$ ]]; then
  echo '::error::Expected a macos-vX.Y.Z or macos-vX.Y.Z-rN release tag.' >&2
  exit 1
fi
version=${BASH_REMATCH[1]}
configured_version=$(node -p 'require("./src-tauri/tauri.conf.json").version')
if [[ "$version" != "$configured_version" ]]; then
  echo "::error::Release tag $tag does not match the Tauri version $configured_version." >&2
  exit 1
fi

for setting in APPLE_SIGNING_IDENTITY APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD \
  APPLE_API_KEY APPLE_API_ISSUER APPLE_API_PRIVATE_KEY; do
  if [[ -z "${!setting:-}" ]]; then
    echo "::error::Configure $setting in GitHub Actions before publishing macOS releases." >&2
    exit 1
  fi
done
identity_pattern='^Developer ID Application: .+ \(([A-Z0-9]{10})\)$'
if [[ ! "$APPLE_SIGNING_IDENTITY" =~ $identity_pattern ]]; then
  echo '::error::APPLE_SIGNING_IDENTITY must be the full Developer ID Application identity, including the Team ID.' >&2
  exit 1
fi
team_id=${BASH_REMATCH[1]}

work_dir=$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/clipshelf-release.XXXXXX")
export APPLE_API_KEY_PATH="$work_dir/notary.p8"
mount_dir="$work_dir/mount"
mounted=false
cleanup() {
  rm -f "$APPLE_API_KEY_PATH" "$work_dir/notary.json"
  if [[ "$mounted" == true ]]; then
    hdiutil detach "$mount_dir" >/dev/null || true
  fi
  rmdir "$mount_dir" "$work_dir" 2>/dev/null || true
}
trap cleanup EXIT
(
  umask 077
  printf '%s\n' "$APPLE_API_PRIVATE_KEY" > "$APPLE_API_KEY_PATH"
)
unset APPLE_API_PRIVATE_KEY

# Tauri imports the PKCS#12, signs the app and DMG, and notarizes and staples the app.
npm run build -- --ci -- --locked
unset APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD

dmg="src-tauri/target/aarch64-apple-darwin/release/bundle/dmg/ClipShelf_${version}_aarch64.dmg"
developer_id="anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] exists and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = \"$team_id\""
codesign --verify --strict --test-requirement "=$developer_id" "$dmg"

mkdir "$mount_dir"
hdiutil attach -readonly -nobrowse -mountpoint "$mount_dir" "$dmg"
mounted=true
app="$mount_dir/ClipShelf.app"
codesign --verify --deep --strict --test-requirement "=$developer_id and identifier \"io.github.clipshelf.desktop\"" "$app"
xcrun stapler validate "$app"
hdiutil detach "$mount_dir"
mounted=false

# Submit the outer DMG separately from Tauri's app notarization and verify its stapled ticket.
notary_auth=(--key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY" --issuer "$APPLE_API_ISSUER")
xcrun notarytool submit "$dmg" "${notary_auth[@]}" --wait --timeout 30m --output-format json | tee "$work_dir/notary.json"
if [[ $(node -p 'require(process.argv[1]).status' "$work_dir/notary.json") != Accepted ]]; then
  submission_id=$(node -p 'require(process.argv[1]).id ?? ""' "$work_dir/notary.json")
  if [[ -n "$submission_id" ]]; then
    xcrun notarytool log "$submission_id" "${notary_auth[@]}" >&2 || true
  fi
  echo '::error::Apple did not accept the DMG for notarization.' >&2
  exit 1
fi
xcrun stapler staple "$dmg"
xcrun stapler validate "$dmg"
codesign --verify --strict --test-requirement "=$developer_id" "$dmg"
