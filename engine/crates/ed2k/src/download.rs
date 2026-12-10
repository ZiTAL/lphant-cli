//! Download progress model, `.met` gap tags and the download queue.

use std::collections::HashMap;

use lphant_core::ed2k::PART_SIZE;
use lphant_core::gaps::GapList;
use lphant_core::md4::md4;

use crate::part::PartFile;
use crate::protocol::FileTag;
use crate::server::SearchResultItem;
use crate::tags::{Tag, TagId, TagValue};

#[derive(Debug, Clone, PartialEq)]
pub struct Download {
    pub name: String,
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
            name: String::new(),
            file_hash,
            size,
            chunk_hashes,
            gaps,
        }
    }

    pub fn from_search(item: &SearchResultItem) -> Option<Self> {
        let size = item.size()? as u64;
        // A single-part file has the same hash as its only chunk. Larger files
        // need the hashset from the peer.
        let chunk_hashes = if size > 0 && size <= PART_SIZE {
            vec![item.hash]
        } else {
            Vec::new()
        };
        let mut download = Self::new(item.hash, size, chunk_hashes);
        download.name = item.name().unwrap_or("").to_string();
        Some(download)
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

    /// MD4 of `data` must match the known hash for `index`.
    pub fn verify_chunk(&self, index: usize, data: &[u8]) -> bool {
        match self.chunk_hashes.get(index) {
            Some(expected) => &md4(data) == expected,
            None => false,
        }
    }

    /// Serializes to an eMule `.part.met` structure, adding the size and the
    /// `GapStart`/`GapEnd` tags (3.51 writes two-character names, no padding).
    pub fn to_part_file(&self, date: u32, mut tags: Vec<Tag>) -> PartFile {
        if !self.name.is_empty()
            && !tags
                .iter()
                .any(|tag| tag.id == TagId::Id(FileTag::Name as u8))
        {
            tags.push(Tag::new(
                TagId::Id(FileTag::Name as u8),
                TagValue::String(self.name.clone()),
            ));
        }
        if !tags
            .iter()
            .any(|tag| tag.id == TagId::Id(FileTag::Size as u8))
        {
            tags.push(Tag::new(
                TagId::Id(FileTag::Size as u8),
                TagValue::Uint32(self.size.min(u32::MAX as u64) as u32),
            ));
        }

        for (index, &(start, end)) in self.gaps.ranges().iter().enumerate() {
            tags.push(Tag::new(
                TagId::Name(format!("\t{index}")),
                TagValue::Uint32(start.min(u32::MAX as u64) as u32),
            ));
            tags.push(Tag::new(
                TagId::Name(format!("\n{index}")),
                TagValue::Uint32(end.min(u32::MAX as u64) as u32),
            ));
        }

        PartFile {
            date,
            file_hash: self.file_hash,
            chunk_hashes: self.chunk_hashes.clone(),
            tags,
        }
    }

    /// Rebuilds the download from a `.part.met` structure.
    pub fn from_part_file(part: &PartFile) -> Self {
        let size = part.file_size().unwrap_or(0) as u64;

        let mut starts: HashMap<String, u32> = HashMap::new();
        let mut gaps = GapList::new();
        for tag in &part.tags {
            let TagId::Name(name) = &tag.id else {
                continue;
            };
            let TagValue::Uint32(value) = &tag.value else {
                continue;
            };
            let mut chars = name.chars();
            let Some(first) = chars.next() else {
                continue;
            };
            let index: String = chars.collect();
            match first {
                '\t' => {
                    starts.insert(index, *value);
                }
                '\n' => {
                    if let Some(start) = starts.get(&index) {
                        gaps.add(*start as u64, *value as u64);
                    }
                }
                _ => {}
            }
        }

        Self {
            name: part.file_name().unwrap_or("").to_string(),
            file_hash: part.file_hash,
            size,
            chunk_hashes: part.chunk_hashes.clone(),
            gaps,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DownloadQueue {
    downloads: Vec<Download>,
}

impl DownloadQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, download: Download) {
        self.downloads.push(download);
    }

    pub fn len(&self) -> usize {
        self.downloads.len()
    }

    pub fn is_empty(&self) -> bool {
        self.downloads.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&Download> {
        self.downloads.get(index)
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut Download> {
        self.downloads.get_mut(index)
    }

    pub fn remove(&mut self, index: usize) -> Option<Download> {
        if index < self.downloads.len() {
            Some(self.downloads.remove(index))
        } else {
            None
        }
    }

    pub fn find_by_hash(&self, hash: &[u8; 16]) -> Option<usize> {
        self.downloads
            .iter()
            .position(|download| download.file_hash == *hash)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Download> {
        self.downloads.iter()
    }

    pub fn total_progress(&self) -> (u64, u64) {
        self.downloads
            .iter()
            .fold((0, 0), |(done, total), download| {
                (done + download.progress_bytes(), total + download.size)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn gaps_round_trip_through_part_met() {
        let mut download = Download::new([0x11; 16], 1_000, vec![[0x22; 16]]);
        download.receive(100, 200);
        download.receive(500, 600);

        let part = download.to_part_file(1_700_000_000, Vec::new());
        let mut bytes = Vec::new();
        part.write(&mut bytes).unwrap();
        let parsed = PartFile::read(&mut std::io::Cursor::new(&bytes)).expect("parse part.met");
        let restored = Download::from_part_file(&parsed);

        assert_eq!(restored.size, 1_000);
        assert_eq!(restored.file_hash, [0x11; 16]);
        assert_eq!(restored.chunk_hashes, vec![[0x22; 16]]);
        assert_eq!(restored.gaps, download.gaps);
    }

    #[test]
    fn verify_chunk_hashes() {
        let data = b"hello world";
        let mut download = Download::new([0; 16], data.len() as u64, vec![md4(data)]);
        assert!(download.verify_chunk(0, data));
        assert!(!download.verify_chunk(0, b"other"));
        assert!(!download.verify_chunk(1, data));
        download.receive(0, data.len() as u64);
        assert!(download.is_complete());
    }

    #[test]
    fn queue_add_find_remove() {
        let first = Download::new([1; 16], 10, Vec::new());
        let second = Download::new([2; 16], 20, Vec::new());

        let mut queue = DownloadQueue::new();
        queue.add(first.clone());
        queue.add(second.clone());

        assert_eq!(queue.len(), 2);
        assert_eq!(queue.find_by_hash(&[2; 16]), Some(1));
        assert_eq!(queue.total_progress(), (0, 30));

        queue.get_mut(0).unwrap().receive(0, 5);
        assert_eq!(queue.total_progress(), (5, 30));

        assert_eq!(
            queue.remove(0),
            Some({
                let mut expected = first;
                expected.receive(0, 5);
                expected
            })
        );
        assert_eq!(queue.len(), 1);
        assert_eq!(queue.find_by_hash(&[1; 16]), None);
    }
}
