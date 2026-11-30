#!/usr/bin/env bash
# Packages Folio for macOS as a Universal (arm64 + x86_64) .app bundle, .dmg installer,
# and portable CLI+app tarball, plus SHA256SUMS and xtask-verified release manifest.
set -euo pipefail

VERSION="${1:-}"
CHANNEL="${2:-stable}"
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DIST_DIR="${ROOT_DIR}/dist"
STAGE_DIR="${ROOT_DIR}/target/macos-stage"

if [[ -z "${VERSION}" ]]; then
  VERSION="$(python3 -c 'import re, pathlib; t=pathlib.Path("Cargo.toml").read_text(); print(re.search(r"version\s*=\s*\"([^\"]+)\"", t).group(1))')"
fi

echo "==> Packaging Folio v${VERSION} (macOS universal, channel=${CHANNEL})"
rm -rf "${STAGE_DIR}"
mkdir -p "${DIST_DIR}" "${STAGE_DIR}"

cargo build --release --target aarch64-apple-darwin -p folio -p folio-cli
cargo build --release --target x86_64-apple-darwin -p folio -p folio-cli

APP_DIR="${STAGE_DIR}/Folio.app"
mkdir -p "${APP_DIR}/Contents/MacOS" "${APP_DIR}/Contents/Resources"

lipo -create \
  "${ROOT_DIR}/target/aarch64-apple-darwin/release/folio" \
  "${ROOT_DIR}/target/x86_64-apple-darwin/release/folio" \
  -output "${APP_DIR}/Contents/MacOS/folio"

lipo -create \
  "${ROOT_DIR}/target/aarch64-apple-darwin/release/folio-cli" \
  "${ROOT_DIR}/target/x86_64-apple-darwin/release/folio-cli" \
  -output "${APP_DIR}/Contents/MacOS/folio-cli"

chmod +x "${APP_DIR}/Contents/MacOS/folio" "${APP_DIR}/Contents/MacOS/folio-cli"
cp "${ROOT_DIR}/assets/app-icon/folio.icns" "${APP_DIR}/Contents/Resources/folio.icns"
sed "s/__VERSION__/${VERSION}/g" "${ROOT_DIR}/packaging/macos/Info.plist" > "${APP_DIR}/Contents/Info.plist"

SIGNED="false"
if [[ -n "${APPLE_SIGNING_IDENTITY:-}" ]]; then
  echo "==> Code-signing Folio.app with ${APPLE_SIGNING_IDENTITY}"
  codesign --force --deep --options runtime --timestamp \
    --sign "${APPLE_SIGNING_IDENTITY}" "${APP_DIR}"
  codesign --verify --deep --strict "${APP_DIR}"
  SIGNED="true"
else
  # Ad-hoc signature keeps Gatekeeper/Mach-O happy on Apple Silicon.
  codesign --force --deep --sign - "${APP_DIR}"
fi

DMG_NAME="Folio-${VERSION}-macos-universal.dmg"
DMG_PATH="${DIST_DIR}/${DMG_NAME}"
DMG_SRC="${STAGE_DIR}/dmg-root"
mkdir -p "${DMG_SRC}"
cp -R "${APP_DIR}" "${DMG_SRC}/Folio.app"
ln -s /Applications "${DMG_SRC}/Applications"

hdiutil create -volname "Folio ${VERSION}" -srcfolder "${DMG_SRC}" -ov -format UDZO "${DMG_PATH}"

if [[ "${SIGNED}" == "true" ]]; then
  codesign --force --timestamp --sign "${APPLE_SIGNING_IDENTITY}" "${DMG_PATH}"
fi

TAR_NAME="Folio-${VERSION}-macos-universal.tar.gz"
TAR_PATH="${DIST_DIR}/${TAR_NAME}"
tar -C "${STAGE_DIR}" -czf "${TAR_PATH}" Folio.app

(
  cd "${DIST_DIR}"
  shasum -a 256 "${DMG_NAME}" "${TAR_NAME}" > "SHA256SUMS-macos-universal.txt"
)

python3 - "${DIST_DIR}" "${VERSION}" "${CHANNEL}" "${SIGNED}" "${FOLIO_BUILD_SHA:-}" "${DMG_NAME}" "${TAR_NAME}" <<'PY'
import datetime, hashlib, json, os, sys

dist, version, channel, signed, sha, dmg_name, tar_name = sys.argv[1:8]
artifacts = []
for name, kind in [(dmg_name, "dmg"), (tar_name, "archive")]:
    path = os.path.join(dist, name)
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    artifacts.append({
        "name": name,
        "kind": kind,
        "sizeBytes": os.path.getsize(path),
        "sha256": h.hexdigest(),
    })

manifest = {
    "schemaVersion": 1,
    "product": "Folio",
    "publisher": "Tervixa Corp",
    "platform": "macos",
    "arch": "universal",
    "version": version,
    "channel": channel,
    "publishedAt": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "sha": sha,
    "signed": signed == "true",
    "artifacts": artifacts,
}
out = os.path.join(dist, "folio-release-manifest-macos-universal.json")
with open(out, "w", encoding="utf-8") as fh:
    json.dump(manifest, fh, indent=2)
    fh.write("\n")
print(f"Wrote {out}")
PY
