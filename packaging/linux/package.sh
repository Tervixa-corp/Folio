#!/usr/bin/env bash
# Packages Folio for Linux x86_64 as a self-contained portable tarball (binaries, desktop entry,
# hicolor icons, and user installer script) plus SHA256SUMS and xtask-verified release manifest.
set -euo pipefail

VERSION="${1:-}"
CHANNEL="${2:-stable}"
ARCH="${3:-x64}"
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DIST_DIR="${ROOT_DIR}/dist"
STAGE_DIR="${ROOT_DIR}/target/linux-stage/folio-${VERSION}-linux-${ARCH}"

if [[ -z "${VERSION}" ]]; then
  VERSION="$(python3 -c 'import re, pathlib; t=pathlib.Path("Cargo.toml").read_text(); print(re.search(r"version\s*=\s*\"([^\"]+)\"", t).group(1))')"
fi

echo "==> Packaging Folio v${VERSION} (Linux ${ARCH}, channel=${CHANNEL})"
rm -rf "${STAGE_DIR}"
mkdir -p "${DIST_DIR}" "${STAGE_DIR}/bin" "${STAGE_DIR}/share/applications" "${STAGE_DIR}/share/icons"

cargo build --release -p folio -p folio-cli

cp "${ROOT_DIR}/target/release/folio" "${STAGE_DIR}/bin/folio"
cp "${ROOT_DIR}/target/release/folio-cli" "${STAGE_DIR}/bin/folio-cli"
chmod +x "${STAGE_DIR}/bin/folio" "${STAGE_DIR}/bin/folio-cli"
cp "${ROOT_DIR}/packaging/linux/in.tervixa.folio.desktop" "${STAGE_DIR}/share/applications/in.tervixa.folio.desktop"
cp -R "${ROOT_DIR}/assets/app-icon/hicolor" "${STAGE_DIR}/share/icons/hicolor"

cat > "${STAGE_DIR}/install-user.sh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PREFIX="${HOME}/.local"
mkdir -p "${PREFIX}/bin" "${PREFIX}/share/applications" "${PREFIX}/share/icons"
install -m 755 "${HERE}/bin/folio" "${PREFIX}/bin/folio"
install -m 755 "${HERE}/bin/folio-cli" "${PREFIX}/bin/folio-cli"
install -m 644 "${HERE}/share/applications/in.tervixa.folio.desktop" "${PREFIX}/share/applications/in.tervixa.folio.desktop"
cp -R "${HERE}/share/icons/hicolor" "${PREFIX}/share/icons/"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "${PREFIX}/share/applications" || true
echo "Installed Folio into ${PREFIX}"
EOF
chmod +x "${STAGE_DIR}/install-user.sh"

TAR_NAME="Folio-${VERSION}-linux-${ARCH}.tar.gz"
TAR_PATH="${DIST_DIR}/${TAR_NAME}"
tar -C "$(dirname "${STAGE_DIR}")" -czf "${TAR_PATH}" "$(basename "${STAGE_DIR}")"

(
  cd "${DIST_DIR}"
  sha256sum "${TAR_NAME}" > "SHA256SUMS-linux-${ARCH}.txt"
)

python3 - "${DIST_DIR}" "${VERSION}" "${CHANNEL}" "${ARCH}" "${FOLIO_BUILD_SHA:-}" "${TAR_NAME}" <<'PY'
import datetime, hashlib, json, os, sys

dist, version, channel, arch, sha, tar_name = sys.argv[1:7]
path = os.path.join(dist, tar_name)
h = hashlib.sha256()
with open(path, "rb") as fh:
    for chunk in iter(lambda: fh.read(65536), b""):
        h.update(chunk)

manifest = {
    "schemaVersion": 1,
    "product": "Folio",
    "publisher": "Tervixa Corp",
    "platform": "linux",
    "arch": arch,
    "version": version,
    "channel": channel,
    "publishedAt": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "sha": sha,
    "signed": False,
    "artifacts": [{
        "name": tar_name,
        "kind": "archive",
        "sizeBytes": os.path.getsize(path),
        "sha256": h.hexdigest(),
    }],
}
out = os.path.join(dist, f"folio-release-manifest-linux-{arch}.json")
with open(out, "w", encoding="utf-8") as fh:
    json.dump(manifest, fh, indent=2)
    fh.write("\n")
print(f"Wrote {out}")
PY
