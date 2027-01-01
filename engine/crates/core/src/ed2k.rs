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
        value.div_ceil(divisor)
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

/// Full eDonkey hash and per-part MD4 hashes of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileHashes {
    pub file_hash: [u8; 16],
    pub part_hashes: Vec<[u8; 16]>,
}

/// Full eDonkey file hash, streaming from disk.
///
/// Large files are read with a sequential page-cache hint and their clean
/// cached pages are dropped afterwards so hashing huge shared files does not
/// pin gigabytes of page cache. The advisories do not modify the file or its
/// open handles, so seeding remains unaffected.
pub fn hash_file(path: impl AsRef<Path>) -> io::Result<[u8; 16]> {
    Ok(hash_file_parts(path)?.file_hash)
}

/// Full eDonkey hash plus every per-part MD4 hash, streaming from disk.
///
/// The returned part hashes can be cached by shared-file uploads to answer
/// `OP_HASHSETREQUEST` without reading the file again.
pub fn hash_file_parts(path: impl AsRef<Path>) -> io::Result<FileHashes> {
    let mut file = File::open(path)?;
    let len = file.metadata().map(|metadata| metadata.len()).unwrap_or(0);
    let advise = crate::page_cache::should_advise(len);
    if advise {
        let _ = crate::page_cache::advise_sequential(&file);
    }
    let result = hash_open_file(&mut file);
    if advise {
        let _ = crate::page_cache::advise_dontneed(&file);
    }
    result
}

fn hash_open_file(file: &mut File) -> io::Result<FileHashes> {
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

    let file_hash = hash_from_chunks(&chunks);
    Ok(FileHashes {
        file_hash,
        part_hashes: chunks,
    })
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

/// Parses an `ed2k://|file|<name>|<size>|<hash>|/` link.
///
/// Returns the file name, size in bytes and the 16-byte MD4 hash. The hash
/// must be exactly 32 hexadecimal characters.
pub fn parse_link(link: &str) -> Result<(String, u64, [u8; 16]), String> {
    let parts: Vec<&str> = link.split('|').collect();
    // ed2k://|file|<name>|<size>|<hash>|/
    if parts.len() < 6 || !parts[0].eq_ignore_ascii_case("ed2k://") || parts[1] != "file" {
        return Err("bad ed2k link".to_string());
    }
    let name = parts[2].to_string();
    if name.is_empty() {
        return Err("missing file name".to_string());
    }
    let size = parts[3]
        .parse::<u64>()
        .map_err(|_| "invalid file size".to_string())?;
    let hash_text = parts[4].as_bytes();
    if hash_text.len() != 32 {
        return Err("hash must be 32 hex characters".to_string());
    }
    let mut hash = [0u8; 16];
    for (index, byte) in hash.iter_mut().enumerate() {
        let high = hex_nibble(hash_text[index * 2])
            .ok_or_else(|| "hash must be 32 hex characters".to_string())?;
        let low = hex_nibble(hash_text[index * 2 + 1])
            .ok_or_else(|| "hash must be 32 hex characters".to_string())?;
        *byte = (high << 4) | low;
    }
    Ok((name, size, hash))
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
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
        let hashes = hash_file_parts(&path).unwrap();
        assert_eq!(hashes.file_hash, hash(&data));
        assert_eq!(hashes.part_hashes, vec![md4(&data)]);
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn hash_file_large_uses_advisory_path() {
        let len = crate::page_cache::CACHE_ADVISE_MIN_BYTES + 4096;
        let path = std::env::temp_dir().join(format!(
            "lphant-ed2k-large-{}-{}.bin",
            std::process::id(),
            len
        ));
        let file = File::create(&path).unwrap();
        file.set_len(len).unwrap();
        drop(file);

        let first = vec![0u8; PART_SIZE as usize];
        let tail = vec![0u8; (len - PART_SIZE) as usize];
        let expected = hash_from_chunks(&[md4(&first), md4(&tail)]);
        assert_eq!(hash_file(&path).unwrap(), expected);
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn parse_link_accepts_valid_links() {
        let (name, size, hash) =
            parse_link("ed2k://|file|test.txt|100|0123456789ABCDEF0123456789abcdef|/").unwrap();
        assert_eq!(name, "test.txt");
        assert_eq!(size, 100);
        assert_eq!(
            hash,
            [
                0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab,
                0xcd, 0xef
            ]
        );

        let (name, size, _) =
            parse_link("ED2K://|file|empty.bin|0|00000000000000000000000000000000|/").unwrap();
        assert_eq!(name, "empty.bin");
        assert_eq!(size, 0);
    }

    #[test]
    fn parse_link_rejects_invalid_links() {
        for (link, error) in [
            (
                "ed2k://|1|a|100|0123456789abcdef0123456789abcdef|/",
                "bad ed2k link",
            ),
            (
                "ed2k://|file||100|0123456789abcdef0123456789abcdef|/",
                "missing file name",
            ),
            (
                "ed2k://|file|a|abc|0123456789abcdef0123456789abcdef|/",
                "invalid file size",
            ),
            (
                "ed2k://|file|a|100|0123|/",
                "hash must be 32 hex characters",
            ),
            (
                "ed2k://|file|a|100|zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz|/",
                "hash must be 32 hex characters",
            ),
            (
                "ed2k://|file|a|100|éééééééééééééééé|/",
                "hash must be 32 hex characters",
            ),
            (
                "ed2k://|file|a|100|0123456789abcdef0123456789abcdef",
                "bad ed2k link",
            ),
        ] {
            assert_eq!(parse_link(link), Err(error.to_string()), "{link}");
        }
    }
}
