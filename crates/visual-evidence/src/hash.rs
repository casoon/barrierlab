use sha2::{Digest, Sha256};

use pixel_diff::RgbaView;

fn hex(digest: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(digest.len() * 2);
    for b in digest {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 15) as usize] as char);
    }
    s
}

/// SHA-256 of `bytes` as 64 lowercase hex characters.
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// SHA-256 of an RGBA8 image, independent of any PNG encoding.
///
/// Hashed bytes, in order: `width` as 4 bytes little-endian, `height` as 4
/// bytes little-endian, then the raw row-major RGBA8 `data` (no padding). The
/// same pixels therefore give the same hash whether they came from a PNG or a
/// raw buffer, and images of different shape never collide by reshaping.
pub fn sha256_rgba_hex(view: RgbaView<'_>) -> String {
    let mut h = Sha256::new();
    h.update(view.width.to_le_bytes());
    h.update(view.height.to_le_bytes());
    h.update(view.data);
    hex(&h.finalize())
}
