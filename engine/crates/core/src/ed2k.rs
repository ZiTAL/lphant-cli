//! eDonkey2000 hashing, ported from Lphant 1.01 `CHash` (`Hash.cs`).
//!
//! A file is split into [`PART_SIZE`] chunks; each chunk is MD4-hashed and the
//! concatenation of the 16-byte chunk hashes is MD4-hashed again. A one-chunk
//! file is just `MD4(file)`.

use crate::md4::md4;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

/// eDonkey chunk ("part") size: 9,728,000 bytes.
pub const PART_SIZE: u64 = 9_728_000;
/// eDonkey crumb size: 486,400 bytes (20 crumbs per part).
pub const CRUMB_SIZE: u64 = 486_400;

fn div_ceil(value: u64, divisor: u64) -> u64 {
    if value == 0 {
        0
    } else {
        (value + divisor - 1) / divisor
    }
}

/// Number of parts in a file of `size` bytes.
pub fn chunk_count(size: u64) -> u64 {
    div_ceil(size, PART_SIZE)
}

/// Number of crumbs in a file of `size` bytes.
pub fn crumb_count(size: u64) -> u64 {
    div_ceil(size, CRUMB_SIZE)
}

/// MD4 of a single part.
pub fn hash_chunk(chunk: &[u8]) -> [u8; 16] {
    md4(chunk)
}

/// Hash of the ordered part hashes (the eDonkey "hashset").
pub fn hash_from_chunks(chunks: &[[u8; 16]]) -> [u8; 16] {
    match chunks {
        [] => md4(&[]),
        [only] => *only,
        _ => {
            let mut joined = Vec::with_capacity(chunks.len() * 16);
            for chunk in chunks {
                joined.extend_from_slice(chunk);
            }
            md4(&joined)
        }
    }
}

/// Full eDonkey file hash for an in-memory buffer.
pub fn hash(data: &[u8]) -> [u8; 16] {
    if data.len() as u64 <= PART_SIZE {
        return md4(data);
    }
    let chunks: Vec<[u8; 16]> = data.chunks(PART_SIZE as usize).map(md4).collect();
    hash_from_chunks(&chunks)
}

/// Full eDonkey file hash, streaming from disk.
pub fn hash_file(path: impl AsRef<Path>) -> io::Result<[u8; 16]> {
    let mut file = File::open(path)?;
    let mut buffer = vec![0u8; PART_SIZE as usize];
    let mut chunks = Vec::new();

    loop {
        let mut filled = 0;
        while filled < buffer.len() {
            let read = file.read(&mut buffer[filled..])?;
            if read == 0 {
                break;
            }
            filled += read;
        }
        if filled == 0 {
            break;
        }
        chunks.push(md4(&buffer[..filled]));
        if filled < buffer.len() {
            break;
        }
    }

    Ok(hash_from_chunks(&chunks))
}

/// Crumbs (first 8 bytes of the MD4) of a single part.
pub fn hash_crumbs(chunk: &[u8]) -> Vec<[u8; 8]> {
    chunk
        .chunks(CRUMB_SIZE as usize)
        .map(|crumb| {
            let digest = md4(crumb);
            let mut short = [0u8; 8];
            short.copy_from_slice(&digest[..8]);
            short
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    fn pattern(len: usize) -> Vec<u8> {
        (0..len).map(|i| ((i * 37 + 11) % 251) as u8).collect()
    }

    #[test]
    fn known_vectors() {
        assert_eq!(hex(&hash(b"")), "31d6cfe0d16ae931b73c59d7e0c089c0");
        assert_eq!(hex(&hash(b"abc")), "a448017aaf21d8525fc10ae87aa6729d");
    }

    #[test]
    fn one_part_is_plain_md4() {
        let data = pattern(PART_SIZE as usize);
        assert_eq!(hash(&data), md4(&data));
        assert_eq!(hex(&hash(&data)), "2249b8cab51dc43112d14248e623abc8");
    }

    #[test]
    fn two_parts() {
        let data = pattern((PART_SIZE + 1_000_000) as usize);
        assert_eq!(hex(&hash(&data)), "599cfb2bbc0a6d2e84a11b0498291823");
    }

    #[test]
    fn three_parts() {
        let data = pattern((2 * PART_SIZE + 123) as usize);
        assert_eq!(hex(&hash(&data)), "f353970ac8013951efed6f0a029156e0");
    }

    #[test]
    fn chunk_and_crumb_counts() {
        assert_eq!(chunk_count(0), 0);
        assert_eq!(chunk_count(1), 1);
        assert_eq!(chunk_count(PART_SIZE), 1);
        assert_eq!(chunk_count(PART_SIZE + 1), 2);
        assert_eq!(crumb_count(CRUMB_SIZE), 1);
        assert_eq!(crumb_count(CRUMB_SIZE + 1), 2);
        assert_eq!(crumb_count(PART_SIZE), 20);
    }

    #[test]
    fn crumbs_take_first_eight_bytes() {
        let crumbs = hash_crumbs(b"abc");
        assert_eq!(crumbs.len(), 1);
        assert_eq!(&crumbs[0][..], &md4(b"abc")[..8]);
    }

    #[test]
    fn hash_file_matches_memory() {
        let data = pattern(1_000_000);
        let path = std::env::temp_dir().join(format!("lphant-ed2k-{}.bin", std::process::id()));
        std::fs::write(&path, &data).unwrap();
        assert_eq!(hash_file(&path).unwrap(), hash(&data));
        std::fs::remove_file(&path).ok();
    }
}
