//! MD5, used by Lphant for the remote/web password (`RemotePassword`).
//!
//! Lphant 1.01 `CInterfaceGateway.CheckPw` hashes the typed password with
//! MD5 and compares the uppercase hex string against `RemotePassword`;
//! the kernel stores the same hash when `setpass` is used.

use md5::{Digest, Md5};

pub fn md5(data: &[u8]) -> [u8; 16] {
    let mut hasher = Md5::new();
    hasher.update(data);
    hasher.finalize().into()
}

/// Uppercase hex, the representation used by `CKernel.HashToString`.
pub fn md5_hex(data: &[u8]) -> String {
    md5(data).iter().map(|byte| format!("{byte:02X}")).collect()
}

#[cfg(test)]
mod tests {
    use super::{md5, md5_hex};

    #[test]
    fn rfc1321_vectors() {
        assert_eq!(md5_hex(b""), "D41D8CD98F00B204E9800998ECF8427E");
        assert_eq!(md5_hex(b"abc"), "900150983CD24FB0D6963F7D28E17F72");
        assert_eq!(
            md5_hex(b"The quick brown fox jumps over the lazy dog"),
            "9E107D9D372BB6826BD81D3542A419D6"
        );
        assert_eq!(md5_hex(b"secret"), "5EBE2294ECD0E0F08EAB7690D2A6EE69");
    }

    #[test]
    fn raw_digest_round_trips() {
        assert_eq!(md5(b"abc")[0], 0x90);
    }
}
