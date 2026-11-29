//! Release manifest verification (`cargo xtask verify-manifest <manifest.json> <artifacts_dir>`).
//!
//! Pure Rust (`std` + `serde_json`), implementing FIPS 180-4 SHA-256 directly so `xtask`
//! keeps zero extra crate dependencies. Validates the schema of `folio-release-manifest-*.json`
//! and verifies every listed artifact's file existence, exact byte length, and SHA-256 digest.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use serde_json::Value;

pub fn run(args: &[&str]) -> Result<(), String> {
    let [manifest_arg, dir_arg] = args else {
        return Err("usage: cargo xtask verify-manifest <manifest.json> <artifacts_dir>".into());
    };
    verify_manifest(Path::new(manifest_arg), Path::new(dir_arg))
}

/// Validates `manifest_path` and checks every listed artifact inside `artifacts_dir`.
pub fn verify_manifest(manifest_path: &Path, artifacts_dir: &Path) -> Result<(), String> {
    let raw = std::fs::read_to_string(manifest_path).map_err(|e| format!("read {}: {e}", manifest_path.display()))?;
    let clean = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let doc: Value = serde_json::from_str(clean).map_err(|e| format!("parse {}: {e}", manifest_path.display()))?;

    let product = doc.get("product").and_then(Value::as_str).unwrap_or("");
    if product != "Folio" {
        return Err(format!("manifest product must be \"Folio\", got {product:?}"));
    }
    for field in ["version", "arch", "channel"] {
        let val = doc.get(field).and_then(Value::as_str).unwrap_or("");
        if val.trim().is_empty() {
            return Err(format!("manifest missing non-empty `{field}` string"));
        }
    }
    if doc.get("signed").and_then(Value::as_bool).is_none() {
        return Err("manifest missing boolean `signed` field".into());
    }

    let artifacts = doc
        .get("artifacts")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| "manifest `artifacts` must be a non-empty array".to_owned())?;

    for (idx, item) in artifacts.iter().enumerate() {
        verify_artifact(idx, item, artifacts_dir)?;
    }

    eprintln!(
        "Manifest OK: {} v{} ({}, {} artifacts verified)",
        product,
        doc["version"].as_str().unwrap_or("?"),
        doc["arch"].as_str().unwrap_or("?"),
        artifacts.len()
    );
    Ok(())
}

fn verify_artifact(idx: usize, item: &Value, artifacts_dir: &Path) -> Result<(), String> {
    let name = item
        .get("name")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty() && !s.contains('/') && !s.contains('\\'))
        .ok_or_else(|| format!("artifact[{idx}]: missing valid filename `name`"))?;
    let expected_size = item.get("sizeBytes").and_then(Value::as_u64).ok_or_else(|| format!("artifact[{idx}] ({name}): missing `sizeBytes`"))?;
    let expected_hash = item
        .get("sha256")
        .and_then(Value::as_str)
        .filter(|s| s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
        .ok_or_else(|| format!("artifact[{idx}] ({name}): `sha256` must be 64 lowercase hex characters"))?;

    let path = artifacts_dir.join(name);
    let meta = std::fs::metadata(&path).map_err(|e| format!("artifact {name}: stat {}: {e}", path.display()))?;
    if meta.len() != expected_size {
        return Err(format!("artifact {name}: size mismatch (manifest={expected_size}, actual={})", meta.len()));
    }
    let actual_hash = sha256_file(&path)?;
    if actual_hash != expected_hash {
        return Err(format!("artifact {name}: sha256 mismatch (manifest={expected_hash}, actual={actual_hash})"));
    }
    Ok(())
}

/// Computes lowercase hex SHA-256 of a file using streaming 64 KiB reads.
pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65_536];
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        if let Some(chunk) = buf.get(..n) {
            hasher.update(chunk);
        }
    }
    Ok(hex_lower(&hasher.finalize()))
}

fn hex_lower(bytes: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for &b in bytes {
        out.push(HEX[usize::from(b >> 4)] as char);
        out.push(HEX[usize::from(b & 0x0f)] as char);
    }
    out
}

/// Pure-Rust FIPS 180-4 streaming SHA-256 hasher.
struct Sha256 {
    state: [u32; 8],
    total_bits: u64,
    buf: [u8; 64],
    buf_len: usize,
}

const H0: [u32; 8] = [0x6a09_e667, 0xbb67_ae85, 0x3c6e_f372, 0xa54f_f53a, 0x510e_527f, 0x9b05_688c, 0x1f83_d9ab, 0x5be0_cd19];

const K: [u32; 64] = [
    0x428a_2f98, 0x7137_4491, 0xb5c0_fbcf, 0xe9b5_dba5, 0x3956_c25b, 0x59f1_11f1, 0x923f_82a4, 0xab1c_5ed5, 0xd807_aa98, 0x1283_5b01, 0x2431_85be,
    0x550c_7dc3, 0x72be_5d74, 0x80de_b1fe, 0x9bdc_06a7, 0xc19b_f174, 0xe49b_69c1, 0xefbe_4786, 0x0fc1_9dc6, 0x240c_a1cc, 0x2de9_2c6f, 0x4a74_84aa,
    0x5cb0_a9dc, 0x76f9_88da, 0x983e_5152, 0xa831_c66d, 0xb003_27c8, 0xbf59_7fc7, 0xc6e0_0bf3, 0xd5a7_9147, 0x06ca_6351, 0x1429_2967, 0x27b7_0a85,
    0x2e1b_2138, 0x4d2c_6dfc, 0x5338_0d13, 0x650a_7354, 0x766a_0abb, 0x81c2_c92e, 0x9272_2c85, 0xa2bf_e8a1, 0xa81a_664b, 0xc24b_8b70, 0xc76c_51a3,
    0xd192_e819, 0xd699_0624, 0xf40e_3585, 0x106a_a070, 0x19a4_c116, 0x1e37_6c08, 0x2748_774c, 0x34b0_bcb5, 0x391c_0cb3, 0x4ed8_aa4a, 0x5b9c_ca4f,
    0x682e_6ff3, 0x748f_82ee, 0x78a5_636f, 0x84c8_7814, 0x8cc7_0208, 0x90be_fffa, 0xa450_6ceb, 0xbef9_a3f7, 0xc671_78f2,
];

impl Sha256 {
    fn new() -> Self {
        Self { state: H0, total_bits: 0, buf: [0; 64], buf_len: 0 }
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_bits = self.total_bits.wrapping_add((data.len() as u64).wrapping_mul(8));
        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            let take = need.min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                self.compress(&block);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            self.compress(&block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn finalize(mut self) -> [u8; 32] {
        let total_bits = self.total_bits;
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if self.buf_len > 56 {
            self.buf[self.buf_len..64].fill(0);
            let block = self.buf;
            self.compress(&block);
            self.buf_len = 0;
        }
        self.buf[self.buf_len..56].fill(0);
        self.buf[56..64].copy_from_slice(&total_bits.to_be_bytes());
        let block = self.buf;
        self.compress(&block);

        let mut out = [0u8; 32];
        for (i, &word) in self.state.iter().enumerate() {
            out[i * 4..(i + 1) * 4].copy_from_slice(&word.to_be_bytes());
        }
        out
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for (slot, chunk) in w.iter_mut().take(16).zip(block.chunks_exact(4)) {
            *slot = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for (wi, ki) in w.into_iter().zip(K) {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(ki).wrapping_add(wi);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
        self.state[5] = self.state[5].wrapping_add(f);
        self.state[6] = self.state[6].wrapping_add(g);
        self.state[7] = self.state[7].wrapping_add(h);
    }
}

#[cfg(test)]
mod tests {
    use super::{Sha256, hex_lower, verify_manifest};

    fn sha256_bytes(data: &[u8]) -> String {
        let mut h = Sha256::new();
        h.update(data);
        hex_lower(&h.finalize())
    }

    #[test]
    fn sha256_matches_nist_test_vectors() {
        assert_eq!(sha256_bytes(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256_bytes(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(
            sha256_bytes(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn verify_manifest_accepts_valid_and_rejects_tampered_artifact() {
        let dir = std::env::temp_dir().join(format!("folio-manifest-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let payload = b"Folio Windows Installer Payload";
        let artifact = dir.join("Folio-3.0.0-x64.msi");
        std::fs::write(&artifact, payload).unwrap();
        let digest = sha256_bytes(payload);

        let manifest_path = dir.join("folio-release-manifest-x64.json");
        let manifest = serde_json::json!({
            "product": "Folio",
            "version": "3.0.0",
            "arch": "x64",
            "channel": "stable",
            "signed": false,
            "artifacts": [{
                "name": "Folio-3.0.0-x64.msi",
                "kind": "msi",
                "sizeBytes": payload.len(),
                "sha256": digest
            }]
        });
        std::fs::write(&manifest_path, manifest.to_string()).unwrap();

        assert!(verify_manifest(&manifest_path, &dir).is_ok());

        // Tamper one byte -> hash check must fail.
        std::fs::write(&artifact, b"Folio Windows Installer PayloaX").unwrap();
        let err = verify_manifest(&manifest_path, &dir).unwrap_err();
        assert!(err.contains("sha256 mismatch"), "expected sha256 mismatch, got: {err}");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
