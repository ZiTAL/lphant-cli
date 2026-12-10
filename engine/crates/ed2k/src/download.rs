//! Download progress model: chunk status derived from missing ranges.

use lphant_core::ed2k::PART_SIZE;
use lphant_core::gaps::GapList;

use crate::part::PartFile;
use crate::server::SearchResultItem;
use crate::tags::Tag;

#[derive(Debug, Clone, PartialEq)]
pub struct Download {
    pub file_hash: [u8; 16],
    pub size: u64,
    /// Per-part hashes once the hashset is known.
    pub chunk_hashes: Vec<[u8; 16]>,
    /// Missing byte ranges, `[start, end)`.
    pub gaps: GapList,
}

impl Download {
    pub fn new(file_hash: [u8; 16], size: u64, chunk_hashes: Vec<[u8; 16]>) -> Self {
        let mut gaps = GapList::new();
        gaps.add(0, size);
        Self {
            file_hash,
            size,
            chunk_hashes,
            gaps,
        }
    }

    pub fn from_search(item: &SearchResultItem) -> Option<Self> {
        let size = item.size()? as u64;
        Some(Self::new(item.hash, size, Vec::new()))
    }

    pub fn chunk_count(&self) -> usize {
        if self.size == 0 {
            0
        } else {
            ((self.size + PART_SIZE - 1) / PART_SIZE) as usize
        }
    }

    pub fn chunk_range(&self, index: usize) -> (u64, u64) {
        let start = index as u64 * PART_SIZE;
        let end = (start + PART_SIZE).min(self.size);
        (start, end)
    }

    pub fn chunk_complete(&self, index: usize) -> bool {
        let (start, end) = self.chunk_range(index);
        end > start && !self.gaps.intersects(start, end)
    }

    /// Marks `[start, end)` as received.
    pub fn receive(&mut self, start: u64, end: u64) {
        self.gaps.fill(start, end);
    }

    pub fn progress_bytes(&self) -> u64 {
        self.size.saturating_sub(self.gaps.covered_bytes())
    }

    pub fn progress_fraction(&self) -> f64 {
        if self.size == 0 {
            1.0
        } else {
            self.progress_bytes() as f64 / self.size as f64
        }
    }

    pub fn is_complete(&self) -> bool {
        self.gaps.is_empty()
    }

    pub fn to_part_file(&self, date: u32, tags: Vec<Tag>) -> PartFile {
        PartFile {
            date,
            file_hash: self.file_hash,
            chunk_hashes: self.chunk_hashes.clone(),
            tags,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::FileTag;
    use crate::tags::{TagId, TagValue};

    #[test]
    fn progress_and_chunks() {
        let mut download = Download::new([0xAB; 16], PART_SIZE + 100, Vec::new());
        assert_eq!(download.chunk_count(), 2);
        assert!(!download.chunk_complete(0));
        assert!(!download.chunk_complete(1));
        assert_eq!(download.progress_bytes(), 0);

        download.receive(0, PART_SIZE);
        assert!(download.chunk_complete(0));
        assert!(!download.chunk_complete(1));
        assert_eq!(download.progress_bytes(), PART_SIZE);
        assert!(!download.is_complete());

        download.receive(PART_SIZE, PART_SIZE + 100);
        assert!(download.is_complete());
        assert_eq!(download.progress_fraction(), 1.0);
    }

    #[test]
    fn from_search_result() {
        let mut payload = 1u32.to_le_bytes().to_vec();
        payload.extend_from_slice(&[0xCD; 16]);
        payload.extend_from_slice(&0x0102_0304u32.to_le_bytes());
        payload.extend_from_slice(&5000u16.to_le_bytes());
        payload.extend_from_slice(&2u32.to_le_bytes());
        Tag::new(
            TagId::Id(FileTag::Name as u8),
            TagValue::String("movie.avi".into()),
        )
        .write(&mut payload)
        .unwrap();
        Tag::new(TagId::Id(FileTag::Size as u8), TagValue::Uint32(10_000_000))
            .write(&mut payload)
            .unwrap();

        let item = SearchResultItem::parse_all(&payload).unwrap().remove(0);
        let download = Download::from_search(&item).unwrap();
        assert_eq!(download.file_hash, [0xCD; 16]);
        assert_eq!(download.size, 10_000_000);
        assert_eq!(download.chunk_count(), 2);
    }
}
