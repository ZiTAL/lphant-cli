//! Piece manager (BEP 3): tracks blocks per piece, assembles the
//! in-memory payload and verifies the SHA-1 hash of every completed
//! piece against the hashes in the `.torrent` metadata.
//!
//! The payload is kept in memory (`Vec<u8>` sized `total_length`); this
//! is the model used by the rest of the engine and is replaced by
//! on-disk storage when the download is wired to files.

use std::fmt;

use crate::sha1::sha1;
use crate::TorrentInfo;

/// The in-memory piece manager refuses absurd torrent sizes.
const MAX_TOTAL_LENGTH: u64 = 256 * 1024 * 1024;

#[derive(Debug)]
pub enum PieceError {
    InvalidPieceLength,
    InvalidTotalLength,
    PieceCountMismatch { expected: usize, found: usize },
    PieceOutOfRange(u32),
    InvalidBlock,
    HashMismatch(u32),
}

impl fmt::Display for PieceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPieceLength => write!(f, "invalid piece length"),
            Self::InvalidTotalLength => write!(f, "invalid total length"),
            Self::PieceCountMismatch { expected, found } => {
                write!(
                    f,
                    "piece count mismatch: expected {expected}, found {found}"
                )
            }
            Self::PieceOutOfRange(index) => write!(f, "piece index out of range: {index}"),
            Self::InvalidBlock => write!(f, "invalid block for piece"),
            Self::HashMismatch(index) => write!(f, "SHA-1 mismatch for piece {index}"),
        }
    }
}

impl std::error::Error for PieceError {}

#[derive(Debug, Clone)]
pub struct PieceManager {
    piece_length: u64,
    total_length: u64,
    piece_hashes: Vec<[u8; 20]>,
    data: Vec<u8>,
    /// Received `(begin, len)` ranges per piece.
    received: Vec<Vec<(u32, u32)>>,
    complete: Vec<bool>,
}

impl PieceManager {
    pub fn new(
        piece_length: u64,
        total_length: u64,
        piece_hashes: Vec<[u8; 20]>,
    ) -> Result<Self, PieceError> {
        if piece_length == 0 || piece_length > u32::MAX as u64 {
            return Err(PieceError::InvalidPieceLength);
        }
        if total_length > MAX_TOTAL_LENGTH {
            return Err(PieceError::InvalidTotalLength);
        }
        let expected = if total_length == 0 {
            0
        } else {
            usize::try_from(total_length.div_ceil(piece_length))
                .map_err(|_| PieceError::InvalidTotalLength)?
        };
        if expected != piece_hashes.len() {
            return Err(PieceError::PieceCountMismatch {
                expected,
                found: piece_hashes.len(),
            });
        }
        let total = usize::try_from(total_length).map_err(|_| PieceError::InvalidTotalLength)?;
        let mut data = Vec::new();
        data.try_reserve_exact(total)
            .map_err(|_| PieceError::InvalidTotalLength)?;
        data.resize(total, 0);
        let mut received = Vec::new();
        received
            .try_reserve_exact(expected)
            .map_err(|_| PieceError::InvalidTotalLength)?;
        received.resize_with(expected, Vec::new);
        let mut complete = Vec::new();
        complete
            .try_reserve_exact(expected)
            .map_err(|_| PieceError::InvalidTotalLength)?;
        complete.resize(expected, false);
        Ok(Self {
            piece_length,
            total_length,
            piece_hashes,
            data,
            received,
            complete,
        })
    }

    pub fn from_torrent(info: &TorrentInfo) -> Result<Self, PieceError> {
        Self::new(info.piece_length, info.total_length, info.pieces.clone())
    }

    pub fn piece_length(&self) -> u64 {
        self.piece_length
    }

    pub fn total_length(&self) -> u64 {
        self.total_length
    }

    pub fn piece_count(&self) -> usize {
        self.piece_hashes.len()
    }

    /// Length in bytes of `index` (the last piece may be shorter).
    pub fn piece_len(&self, index: u32) -> Result<u32, PieceError> {
        let index = index as usize;
        if index >= self.piece_count() {
            return Err(PieceError::PieceOutOfRange(index as u32));
        }
        let start = index as u64 * self.piece_length;
        let remaining = self.total_length - start;
        Ok(remaining.min(self.piece_length) as u32)
    }

    fn piece_range(&self, index: u32) -> Result<(usize, usize), PieceError> {
        let len = self.piece_len(index)? as usize;
        let start = index as usize * self.piece_length as usize;
        Ok((start, start + len))
    }

    pub fn is_complete(&self, index: u32) -> bool {
        self.complete.get(index as usize).copied().unwrap_or(false)
    }

    pub fn completed_count(&self) -> usize {
        self.complete.iter().filter(|done| **done).count()
    }

    pub fn all_complete(&self) -> bool {
        self.complete.iter().all(|done| *done)
    }

    pub fn missing_pieces(&self) -> Vec<u32> {
        self.complete
            .iter()
            .enumerate()
            .filter(|(_, done)| !**done)
            .map(|(index, _)| index as u32)
            .collect()
    }

    pub fn piece_data(&self, index: u32) -> Result<&[u8], PieceError> {
        let (start, end) = self.piece_range(index)?;
        Ok(&self.data[start..end])
    }

    /// Whole assembled payload (meaningful only once all pieces verify).
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    fn is_covered(&self, index: u32, begin: u32, len: u32) -> bool {
        // The requested interval must be contained in the union of the
        // received ranges; walk them in begin order.
        let end = begin.saturating_add(len);
        let mut ranges: Vec<(u32, u32)> = self.received[index as usize]
            .iter()
            .map(|&(b, l)| (b, b.saturating_add(l)))
            .collect();
        ranges.sort_unstable();
        let mut covered_to = begin;
        for (start, range_end) in ranges {
            if range_end <= covered_to {
                continue;
            }
            if start > covered_to {
                return false;
            }
            covered_to = range_end;
            if covered_to >= end {
                return true;
            }
        }
        covered_to >= end
    }

    /// First not-yet-covered block of `index` at `block_size` granularity,
    /// or `None` when the piece is fully covered (or complete).
    pub fn next_block(
        &self,
        index: u32,
        block_size: u32,
    ) -> Result<Option<(u32, u32)>, PieceError> {
        let piece_len = self.piece_len(index)?;
        if block_size == 0 {
            return Err(PieceError::InvalidBlock);
        }
        if self.is_complete(index) {
            return Ok(None);
        }
        let mut begin = 0u32;
        while begin < piece_len {
            let len = block_size.min(piece_len - begin);
            if !self.is_covered(index, begin, len) {
                return Ok(Some((begin, len)));
            }
            begin += len;
        }
        Ok(None)
    }

    /// Stores one `piece` block. Returns `true` when this block completes
    /// the piece and its SHA-1 hash verifies. On a hash mismatch the
    /// piece is discarded (so it can be re-requested) and
    /// [`PieceError::HashMismatch`] is returned.
    pub fn insert_block(
        &mut self,
        index: u32,
        begin: u32,
        block: &[u8],
    ) -> Result<bool, PieceError> {
        let piece_len = self.piece_len(index)?;
        let block_len = u32::try_from(block.len()).map_err(|_| PieceError::InvalidBlock)?;
        if block.is_empty()
            || begin
                .checked_add(block_len)
                .is_none_or(|end| end > piece_len)
        {
            return Err(PieceError::InvalidBlock);
        }
        if self.is_complete(index) {
            return Err(PieceError::InvalidBlock);
        }
        let (start, _) = self.piece_range(index)?;
        let offset = start + begin as usize;
        self.data[offset..offset + block.len()].copy_from_slice(block);
        self.received[index as usize].push((begin, block.len() as u32));

        if !self.is_covered(index, 0, piece_len) {
            return Ok(false);
        }

        let (start, end) = self.piece_range(index)?;
        if sha1(&self.data[start..end]) == self.piece_hashes[index as usize] {
            self.complete[index as usize] = true;
            self.received[index as usize].clear();
            Ok(true)
        } else {
            self.data[start..end].fill(0);
            self.received[index as usize].clear();
            Err(PieceError::HashMismatch(index))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sha1::sha1;

    fn hashes_for(data: &[u8], piece_length: usize) -> Vec<[u8; 20]> {
        data.chunks(piece_length).map(sha1).collect()
    }

    #[test]
    fn assembles_out_of_order_blocks() {
        let data: Vec<u8> = (0..40u8).collect();
        let mut manager = PieceManager::new(16, data.len() as u64, hashes_for(&data, 16)).unwrap();
        assert_eq!(manager.piece_count(), 3);
        assert_eq!(manager.piece_len(2).unwrap(), 8);

        // Piece 0 in reverse block order.
        assert!(!manager.insert_block(0, 8, &data[8..16]).unwrap());
        assert_eq!(manager.next_block(0, 8).unwrap(), Some((0, 8)));
        assert!(manager.insert_block(0, 0, &data[0..8]).unwrap());
        assert!(manager.is_complete(0));
        assert_eq!(manager.piece_data(0).unwrap(), &data[0..16]);

        // Remaining pieces, single blocks.
        assert!(manager.insert_block(1, 0, &data[16..32]).unwrap());
        assert!(manager.insert_block(2, 0, &data[32..40]).unwrap());
        assert!(manager.all_complete());
        assert_eq!(manager.data(), data.as_slice());
    }

    #[test]
    fn hash_mismatch_discards_piece_and_allows_retry() {
        let data = b"correct piece contents".to_vec();
        let mut manager = PieceManager::new(22, data.len() as u64, hashes_for(&data, 22)).unwrap();
        let mut corrupt = data.clone();
        corrupt[0] ^= 0xFF;
        assert!(matches!(
            manager.insert_block(0, 0, &corrupt),
            Err(PieceError::HashMismatch(0))
        ));
        assert!(!manager.is_complete(0));
        assert_eq!(manager.next_block(0, 22).unwrap(), Some((0, 22)));

        assert!(manager.insert_block(0, 0, &data).unwrap());
        assert!(manager.all_complete());
    }

    #[test]
    fn rejects_invalid_pieces_and_blocks() {
        let data = vec![7u8; 20];
        assert!(matches!(
            PieceManager::new(0, 20, hashes_for(&data, 20)),
            Err(PieceError::InvalidPieceLength)
        ));
        assert!(matches!(
            PieceManager::new(20, 20, vec![[0u8; 20]; 2]),
            Err(PieceError::PieceCountMismatch {
                expected: 1,
                found: 2
            })
        ));

        let mut manager = PieceManager::new(20, 20, hashes_for(&data, 20)).unwrap();
        assert!(matches!(
            manager.insert_block(1, 0, b"x"),
            Err(PieceError::PieceOutOfRange(1))
        ));
        assert!(matches!(
            manager.insert_block(0, 18, &[1, 2, 3]),
            Err(PieceError::InvalidBlock)
        ));
        assert!(matches!(
            manager.insert_block(0, 0, b""),
            Err(PieceError::InvalidBlock)
        ));
        assert!(matches!(
            manager.next_block(0, 0),
            Err(PieceError::InvalidBlock)
        ));
    }

    #[test]
    fn rejects_oversized_total_length_before_allocation() {
        let error = PieceManager::new(u32::MAX as u64, u32::MAX as u64 + 1, vec![[0u8; 20]; 2])
            .unwrap_err();
        assert!(matches!(error, PieceError::InvalidTotalLength));
    }
}
