//! eMule aMule-compatible protocol obfuscation (CryptLayer).
//!
//! Implements the client-to-client RC4 obfuscation handshake used by modern
//! eMule/aMule peers. Key derivation and wire layout follow aMule's
//! `EncryptedStreamSocket.cpp` and the eMule protocol obfuscation spec.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use lphant_core::md5::md5;

/// `MAGICVALUE_SYNC` from aMule `EncryptedStreamSocket.cpp`.
pub const MAGIC_VALUE_SYNC: u32 = 0x835E_6FC4;
const MAGIC_REQUESTER: u8 = 34;
const MAGIC_SERVER: u8 = 203;
const RC4_DISCARD_BYTES: usize = 1024; // discard the weak RC4 prefix

static RANDOM_COUNTER: AtomicU64 = AtomicU64::new(0);

fn random_bytes(length: usize) -> Vec<u8> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0);
    let counter = RANDOM_COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut seed = format!("{}-{}-{counter}", std::process::id(), nanos).into_bytes();
    let mut out = Vec::with_capacity(length + 16);
    while out.len() < length {
        let digest = md5(&seed);
        out.extend_from_slice(&digest);
        seed = digest.to_vec();
    }
    out.truncate(length);
    out
}

/// Generates a random key part, a non-protocol marker byte and 0..15 bytes
/// of handshake padding for a client-to-client obfuscation request.
pub fn random_client_material() -> ([u8; 4], u8, Vec<u8>) {
    let bytes = random_bytes(1 + 4 + 1 + 15);
    let mut marker = bytes[0];
    let mut slot = 0;
    while matches!(marker, 0xE3 | 0xC5 | 0xD4) {
        slot += 1;
        marker = bytes[slot % bytes.len()];
    }
    let key_part = [bytes[1], bytes[2], bytes[3], bytes[4]];
    let padding_len = bytes[5] as usize % 16;
    let padding = bytes[6..6 + padding_len.min(bytes.len() - 6)].to_vec();
    (key_part, marker, padding)
}

/// RC4 stream cipher used by the CryptLayer.
#[derive(Clone)]
pub struct Rc4 {
    state: [u8; 256],
    i: u8,
    j: u8,
}

impl Rc4 {
    pub fn new(key: &[u8; 16]) -> Self {
        let mut state = [0u8; 256];
        for (index, value) in state.iter_mut().enumerate() {
            *value = index as u8;
        }
        let mut j = 0u8;
        for i in 0..256 {
            j = j.wrapping_add(state[i]).wrapping_add(key[i % key.len()]);
            state.swap(i, j as usize);
        }
        Self { state, i: 0, j: 0 }
    }

    pub fn discard(&mut self, bytes: usize) {
        for _ in 0..bytes {
            let _ = self.next_byte();
        }
    }

    fn next_byte(&mut self) -> u8 {
        self.i = self.i.wrapping_add(1);
        self.j = self.j.wrapping_add(self.state[self.i as usize]);
        self.state.swap(self.i as usize, self.j as usize);
        let index = self.state[self.i as usize].wrapping_add(self.state[self.j as usize]);
        self.state[index as usize]
    }

    pub fn apply(&mut self, bytes: &mut [u8]) {
        for byte in bytes {
            *byte ^= self.next_byte();
        }
    }
}

/// Outgoing client-to-client obfuscation keys and request bytes.
pub struct ClientObfuscation {
    pub send: Rc4,
    pub recv: Rc4,
    pub request: Vec<u8>,
}

pub fn start_client_obfuscation(
    peer_user_hash: &[u8; 16],
    key_part: [u8; 4],
    marker: u8,
    padding: &[u8],
) -> ClientObfuscation {
    let mut key_data = [0u8; 21];
    key_data[..16].copy_from_slice(peer_user_hash);
    key_data[17..].copy_from_slice(&key_part);

    key_data[16] = MAGIC_REQUESTER;
    let send_key = md5(&key_data);
    key_data[16] = MAGIC_SERVER;
    let recv_key = md5(&key_data);

    let mut send = Rc4::new(&send_key);
    send.discard(RC4_DISCARD_BYTES);
    let mut recv = Rc4::new(&recv_key);
    recv.discard(RC4_DISCARD_BYTES);

    let mut encrypted = Vec::with_capacity(7 + padding.len());
    encrypted.extend_from_slice(&MAGIC_VALUE_SYNC.to_le_bytes());
    encrypted.push(0); // ENM_OBFUSCATION
    encrypted.push(0); // preferred: ENM_OBFUSCATION
    encrypted.push(padding.len() as u8);
    encrypted.extend_from_slice(padding);
    send.apply(&mut encrypted);

    let mut request = Vec::with_capacity(5 + encrypted.len());
    request.push(marker);
    request.extend_from_slice(&key_part);
    request.extend_from_slice(&encrypted);

    ClientObfuscation {
        send,
        recv,
        request,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rc4_round_trips_with_full_16_byte_key() {
        let key = *b"0123456789abcdef";
        let mut cipher = Rc4::new(&key);
        let mut data = *b"0123456789abcdef";
        let original = data;
        cipher.apply(&mut data);
        assert_ne!(data, original);
        let mut decipher = Rc4::new(&key);
        decipher.apply(&mut data);
        assert_eq!(data, original);
    }

    #[test]
    fn obfuscation_request_layout_is_encrypted_after_marker_and_keypart() {
        let hash = [0x11; 16];
        let key_part = [1, 2, 3, 4];
        let first = start_client_obfuscation(&hash, key_part, 0x7A, &[9, 8, 7]);
        let second = start_client_obfuscation(&hash, key_part, 0x7A, &[9, 8, 7]);
        assert_eq!(first.request, second.request);
        assert_eq!(&first.request[..5], &[0x7A, 1, 2, 3, 4]);
        assert_eq!(first.request.len(), 5 + 4 + 1 + 1 + 1 + 3);
        assert_ne!(&first.request[5..9], &MAGIC_VALUE_SYNC.to_le_bytes());
    }
}
