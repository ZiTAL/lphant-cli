//! Download progress model, `.met` gap tags and the download queue.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io::{self, Cursor, Write};
use std::path::{Path, PathBuf};

use lphant_core::ed2k::PART_SIZE;
use lphant_core::gaps::GapList;
use lphant_core::md4::md4;
use lphant_core::partfile::PartFileStore;

use crate::part::PartFile;
use crate::protocol::FileTag;
use crate::protocol::PartMet;
use crate::server::SearchResultItem;
use crate::tags::{Tag, TagId, TagValue};

/// Download priorities, matching Lphant 1.01 `Constants.Priority`.
pub const PRIORITY_VERY_LOW: u8 = 4;
pub const PRIORITY_LOW: u8 = 0;
pub const PRIORITY_NORMAL: u8 = 1;
pub const PRIORITY_HIGH: u8 = 2;
pub const PRIORITY_VERY_HIGH: u8 = 3;
pub const PRIORITY_AUTO: u8 = 5;

/// File states, matching Lphant 1.01 `Protocol.FileState`.
pub const STATE_READY: u8 = 0;
pub const STATE_PAUSE: u8 = 1;
pub const STATE_STOPPED: u8 = 2;
pub const STATE_COMPLETING: u8 = 8;
pub const STATE_COMPLETE: u8 = 9;

#[derive(Debug, Clone, PartialEq)]
pub struct Download {
    pub name: String,
    pub file_hash: [u8; 16],
    pub size: u64,
    /// Per-part hashes once the hashset is known.
    pub chunk_hashes: Vec<[u8; 16]>,
    /// Missing byte ranges, `[start, end)`.
    pub gaps: GapList,
    /// `Constants.Priority` value for downloads (`.met` tag `Priority`).
    pub down_priority: u8,
    /// `Constants.Priority` value for uploads (`.met` tag `UploadPriority`).
    pub up_priority: u8,
    /// `Protocol.FileState` value (`.met` tag `State`).
    pub state: u8,
    /// Local or peer-provided comment (persisted as named `.met` tag).
    pub comment: String,
    /// Local or peer-provided rating in `0..=5`.
    pub rating: u8,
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
            down_priority: PRIORITY_NORMAL,
            up_priority: PRIORITY_NORMAL,
            state: STATE_READY,
            comment: String::new(),
            rating: 0,
        }
    }

    pub fn from_search(item: &SearchResultItem) -> Option<Self> {
        let size = item.size64()?;
        // A single-part file has the same hash as its only chunk. Larger files
        // need the hashset from the peer.
        let chunk_hashes = if size > 0 && size <= PART_SIZE {
            vec![item.hash]
        } else {
            Vec::new()
        };
        let mut download = Self::new(item.hash, size, chunk_hashes);
        download.name = item.name().unwrap_or("").to_string();
        download.rating = item.rating().unwrap_or(0);
        if let Some(comment) = item.comment() {
            download.comment = comment.to_string();
        }
        Some(download)
    }

    pub fn chunk_count(&self) -> usize {
        if self.size == 0 {
            0
        } else {
            self.size.div_ceil(PART_SIZE) as usize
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

    pub fn is_stopped(&self) -> bool {
        self.state == STATE_STOPPED
    }

    pub fn stop(&mut self) {
        self.state = STATE_STOPPED;
    }

    pub fn resume(&mut self) {
        self.state = STATE_READY;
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
        let large = self.size > u32::MAX as u64;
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
                if large {
                    TagValue::Uint64(self.size)
                } else {
                    TagValue::Uint32(self.size as u32)
                },
            ));
        }
        let high_size = (self.size >> 32) as u32;
        if !large
            && high_size > 0
            && !tags
                .iter()
                .any(|tag| tag.id == TagId::Id(FileTag::FileSizeHi as u8))
        {
            tags.push(Tag::new(
                TagId::Id(FileTag::FileSizeHi as u8),
                TagValue::Uint32(high_size),
            ));
        }

        // The 3.51 kernel writes priority/state as Uint32 (verified against a
        // real `001.part.met`), plus `Transfered` and `LastSeenComplete`.
        // Large files use eMule's 64-bit tag type for byte counts/gaps.
        for (file_tag, value) in [
            (FileTag::Priority, self.down_priority as u32),
            (FileTag::UploadPriority, self.up_priority as u32),
            (FileTag::State, self.state as u32),
            (FileTag::Transfered, self.progress_bytes() as u32),
            (FileTag::LastSeenComplete, 0),
        ] {
            if !tags.iter().any(|tag| tag.id == TagId::Id(file_tag as u8)) {
                let tag_value = if large && file_tag == FileTag::Transfered {
                    TagValue::Uint64(self.progress_bytes())
                } else {
                    TagValue::Uint32(value)
                };
                tags.push(Tag::new(TagId::Id(file_tag as u8), tag_value));
            }
        }

        if !self.comment.is_empty()
            && !tags
                .iter()
                .any(|tag| tag.id == TagId::Name("lphantComment".to_string()))
        {
            tags.push(Tag::new(
                TagId::Name("lphantComment".to_string()),
                TagValue::String(self.comment.clone()),
            ));
        }
        if self.rating > 0
            && !tags
                .iter()
                .any(|tag| tag.id == TagId::Name("lphantRating".to_string()))
        {
            tags.push(Tag::new(
                TagId::Name("lphantRating".to_string()),
                TagValue::Uint8(self.rating.min(5)),
            ));
        }

        for (index, &(start, end)) in self.gaps.ranges().iter().enumerate() {
            if large {
                tags.push(Tag::new(
                    TagId::Name(format!("\t{index}")),
                    TagValue::Uint64(start),
                ));
                tags.push(Tag::new(
                    TagId::Name(format!("\n{index}")),
                    TagValue::Uint64(end),
                ));
            } else {
                tags.push(Tag::new(
                    TagId::Name(format!("\t{index}")),
                    TagValue::Uint32(start as u32),
                ));
                tags.push(Tag::new(
                    TagId::Name(format!("\n{index}")),
                    TagValue::Uint32(end as u32),
                ));
            }
        }

        let mut part = PartFile::new(date, self.file_hash, self.chunk_hashes.clone(), tags);
        if large {
            part.format = PartMet::EMuleLarge;
        }
        part
    }

    /// Rebuilds the download from a `.part.met` structure.
    pub fn from_part_file(part: &PartFile) -> Self {
        let size = match part.tag_value(FileTag::Size) {
            Some(TagValue::Uint64(size)) => *size,
            Some(TagValue::Uint32(low)) => {
                let high = match part.tag_value(FileTag::FileSizeHi) {
                    Some(TagValue::Uint32(value)) => u64::from(*value),
                    _ => 0,
                };
                u64::from(*low) | (high << 32)
            }
            _ => 0,
        };

        let mut starts: HashMap<String, u64> = HashMap::new();
        let mut gaps = GapList::new();
        let mut down_priority = PRIORITY_NORMAL;
        let mut up_priority = PRIORITY_NORMAL;
        let mut state = STATE_READY;
        let mut comment = String::new();
        let mut rating = 0u8;
        for tag in &part.tags {
            if let TagId::Name(name) = &tag.id {
                match (name.as_str(), &tag.value) {
                    ("lphantComment", TagValue::String(value)) => comment = value.clone(),
                    ("lphantRating", TagValue::Uint8(value)) => rating = (*value).min(5),
                    ("lphantRating", TagValue::Uint32(value)) => rating = (*value).min(5) as u8,
                    _ => {}
                }
            }
            if let TagId::Id(id) = tag.id {
                let value = match &tag.value {
                    TagValue::Uint8(value) => Some(*value),
                    TagValue::Uint32(value) => Some(*value as u8),
                    _ => None,
                };
                match FileTag::from_u8(id) {
                    Some(FileTag::Priority) if value.is_some() => down_priority = value.unwrap(),
                    Some(FileTag::UploadPriority) if value.is_some() => {
                        up_priority = value.unwrap()
                    }
                    Some(FileTag::State) if value.is_some() => state = value.unwrap(),
                    _ => {}
                }
            }
            let TagId::Name(name) = &tag.id else {
                continue;
            };
            let value = match &tag.value {
                TagValue::Uint32(value) => u64::from(*value),
                TagValue::Uint64(value) => *value,
                _ => continue,
            };
            let mut chars = name.chars();
            let Some(first) = chars.next() else {
                continue;
            };
            let index: String = chars.collect();
            match first {
                '\t' => {
                    starts.insert(index, value);
                }
                '\n' => {
                    if let Some(start) = starts.get(&index) {
                        let mut end = value;
                        if end == u32::MAX as u64 && size > end {
                            // Legacy 32-bit `.met` gap tags truncate an end
                            // at end-of-file for >4 GiB downloads.
                            end = size;
                        }
                        gaps.add(*start, end);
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
            down_priority,
            up_priority,
            state,
            comment,
            rating,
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

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Download> {
        self.downloads.iter_mut()
    }

    pub fn total_progress(&self) -> (u64, u64) {
        self.downloads
            .iter()
            .fold((0, 0), |(done, total), download| {
                (done + download.progress_bytes(), total + download.size)
            })
    }

    /// Saves every download in `dir` as a `NNN.part` + `NNN.part.met` pair,
    /// following the kernel convention (first free number from `001`,
    /// zero-padded; see `CFile` in 1.09). A pair whose `.part.met` already
    /// carries the download's hash is reused, so re-saving is idempotent
    /// and never creates duplicates; pairs not in the queue are left
    /// untouched. The `.part` file is sized to the download (existing
    /// contents are preserved) and the `.met` is written to a temporary
    /// file that is then renamed over `{NNN}.part.met`.
    pub fn save_to_dir(&self, dir: &Path, date: u32) -> io::Result<()> {
        self.save_to_dir_with_preallocate(dir, date, false)
    }

    /// Like [`Self::save_to_dir`], optionally preallocating new `.part`
    /// files to their full size. Existing/resumed `.part` files keep their
    /// contents and are only extended sparsely when shorter.
    pub fn save_to_dir_with_preallocate(
        &self,
        dir: &Path,
        date: u32,
        preallocate: bool,
    ) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let (mut taken, mut by_hash) = scan_download_dir(dir)?;
        let mut used: BTreeSet<String> = BTreeSet::new();

        for download in &self.downloads {
            let stem = match by_hash
                .remove(&download.file_hash)
                .filter(|stem| !used.contains(stem))
            {
                Some(stem) => stem,
                None => allocate_stem(&mut taken),
            };
            used.insert(stem.clone());

            let part_path = dir.join(format!("{stem}.part"));
            {
                let mut store = PartFileStore::open_with_preallocate(&part_path, preallocate)?;
                if store.len() != download.size {
                    store.set_len(download.size)?;
                }
            }

            let tmp_path = dir.join(format!("{stem}.part.met.tmp"));
            {
                let part_file = download.to_part_file(date, Vec::new());
                let mut file = fs::File::create(&tmp_path)?;
                part_file.write(&mut file)?;
                file.flush()?;
            }
            fs::rename(&tmp_path, dir.join(format!("{stem}.part.met")))?;
        }

        Ok(())
    }

    /// Like [`Self::save_to_dir`], but only persists incomplete downloads.
    /// Completed files have been renamed to their final name and their
    /// `.part.met` metadata removed, so they must not be recreated.
    pub fn save_pending_to_dir(&self, dir: &Path, date: u32) -> io::Result<()> {
        self.save_pending_to_dir_with_preallocate(dir, date, false)
    }

    /// Like [`Self::save_pending_to_dir`], with optional preallocation of
    /// newly created `.part` files.
    pub fn save_pending_to_dir_with_preallocate(
        &self,
        dir: &Path,
        date: u32,
        preallocate: bool,
    ) -> io::Result<()> {
        let pending = Self {
            downloads: self
                .downloads
                .iter()
                .filter(|download| !download.is_complete())
                .cloned()
                .collect(),
        };
        pending.save_to_dir_with_preallocate(dir, date, preallocate)
    }

    /// Loads the queue saved in `dir` (see [`Self::save_to_dir`]).
    ///
    /// Mirrors the kernel startup scan (`LoadIncompletedFiles`): every
    /// `*.part` file is paired with its `.part.met` (falling back to
    /// `.part.met.backup`), pairs that fail to parse are skipped, and a
    /// missing directory yields an empty queue. Entries are returned in
    /// file-name order. If a `.part` file is shorter than the download,
    /// the missing tail is added back to the gaps.
    pub fn load_from_dir(dir: &Path) -> io::Result<Self> {
        let mut queue = Self::new();

        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(queue),
            Err(error) => return Err(error),
        };

        let mut part_files: Vec<PathBuf> = Vec::new();
        for entry in entries {
            let path = entry?.path();
            if path.extension().map(|ext| ext == "part").unwrap_or(false) {
                part_files.push(path);
            }
        }
        part_files.sort();

        for part_path in part_files {
            let Some(stem) = part_path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
            else {
                continue;
            };
            let Some(part) = read_met(dir, &stem) else {
                continue;
            };
            let mut download = Download::from_part_file(&part);
            if let Ok(metadata) = fs::metadata(&part_path) {
                if download.size == u32::MAX as u64 && metadata.len() > download.size {
                    // Repair legacy 32-bit-truncated metadata when the
                    // preallocated .part still carries the true 64-bit size.
                    let old_size = download.size;
                    download.size = metadata.len();
                    download.gaps.add(old_size, download.size);
                } else if metadata.len() < download.size {
                    download.gaps.add(metadata.len(), download.size);
                }
            }
            if let Some(existing) = queue.find_by_hash(&download.file_hash) {
                let current = &mut queue.downloads[existing];
                let better_progress = download.progress_bytes() > current.progress_bytes();
                let fills_hashset =
                    current.chunk_hashes.is_empty() && !download.chunk_hashes.is_empty();
                if better_progress || fills_hashset {
                    *current = download;
                }
                continue;
            }
            queue.add(download);
        }

        Ok(queue)
    }

    /// Returns the `.part` path for `download` inside `dir`, creating the
    /// directory if needed. Reuses the stem of an existing pair whose
    /// `.part.met` carries the download's hash, otherwise allocates the
    /// first free `NNN` stem (the same rule as [`Self::save_to_dir`]).
    pub fn store_path_for(&self, dir: &Path, download: &Download) -> io::Result<PathBuf> {
        fs::create_dir_all(dir)?;
        let (mut taken, by_hash) = scan_download_dir(dir)?;
        let stem = by_hash
            .get(&download.file_hash)
            .cloned()
            .unwrap_or_else(|| allocate_stem(&mut taken));
        Ok(dir.join(format!("{stem}.part")))
    }
}

/// Extracts the stem (`001`) from a `001.part`, `001.part.met` or
/// `001.part.met.backup` file name.
fn part_stem(name: &str) -> Option<String> {
    for suffix in [".part.met.backup", ".part.met", ".part"] {
        if let Some(stem) = name.strip_suffix(suffix) {
            if !stem.is_empty() {
                return Some(stem.to_string());
            }
        }
    }
    None
}

/// Reads `{stem}.part.met`, falling back to `{stem}.part.met.backup`.
fn read_met(dir: &Path, stem: &str) -> Option<PartFile> {
    for suffix in [".part.met", ".part.met.backup"] {
        let Ok(bytes) = fs::read(dir.join(format!("{stem}{suffix}"))) else {
            continue;
        };
        if let Ok(part) = PartFile::read(&mut Cursor::new(&bytes)) {
            return Some(part);
        }
    }
    None
}

type DownloadDirIndex = (BTreeSet<String>, HashMap<[u8; 16], String>);

/// Scans `dir` for the stems already in use and the file hash each
/// readable `.part.met` (or backup) belongs to.
fn scan_download_dir(dir: &Path) -> io::Result<DownloadDirIndex> {
    let mut stems: BTreeSet<String> = BTreeSet::new();
    for entry in fs::read_dir(dir)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if let Some(stem) = part_stem(&name) {
            stems.insert(stem);
        }
    }

    let mut by_hash: HashMap<[u8; 16], String> = HashMap::new();
    for stem in &stems {
        if let Some(part) = read_met(dir, stem) {
            by_hash
                .entry(part.file_hash)
                .or_insert_with(|| stem.clone());
        }
    }

    Ok((stems, by_hash))
}

/// Returns the first free `NNN` stem (starting at `001`) and reserves it.
fn allocate_stem(taken: &mut BTreeSet<String>) -> String {
    let mut number: u32 = 1;
    loop {
        let stem = format!("{number:03}");
        if !taken.contains(&stem) {
            taken.insert(stem.clone());
            return stem;
        }
        number += 1;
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
        assert_eq!(restored.down_priority, PRIORITY_NORMAL);
        assert_eq!(restored.up_priority, PRIORITY_NORMAL);
        assert_eq!(restored.state, STATE_READY);
    }

    #[test]
    fn large_file_gaps_round_trip_through_part_met() {
        let size = 10_000_000_000u64;
        let mut download = Download::new([0x55; 16], size, Vec::new());
        download.receive(0, 6_000_000_000);
        download.receive(8_000_000_000, 9_000_000_000);
        let part = download.to_part_file(1_700_000_000, Vec::new());
        assert_eq!(part.format, PartMet::EMuleLarge);
        let mut bytes = Vec::new();
        part.write(&mut bytes).unwrap();
        assert_eq!(bytes[0], 0xE2);
        let parsed = PartFile::read(&mut std::io::Cursor::new(&bytes)).expect("parse part.met");
        assert_eq!(parsed.format, PartMet::EMuleLarge);
        let restored = Download::from_part_file(&parsed);
        assert_eq!(restored.size, size);
        assert_eq!(
            restored.gaps.ranges(),
            &[
                (6_000_000_000, 8_000_000_000),
                (9_000_000_000, 10_000_000_000)
            ]
        );
        assert_eq!(restored.progress_bytes(), 7_000_000_000);
        // The persisted large format survives another round-trip.
        let second = Download::from_part_file(
            &PartFile::read(&mut std::io::Cursor::new({
                let mut again = Vec::new();
                restored
                    .to_part_file(1_700_000_100, Vec::new())
                    .write(&mut again)
                    .unwrap();
                again
            }))
            .unwrap(),
        );
        assert_eq!(second.gaps, restored.gaps);
    }

    #[test]
    fn priority_and_state_round_trip_through_part_met() {
        let mut download = Download::new([0x33; 16], 500, vec![[0x44; 16]]);
        download.down_priority = PRIORITY_HIGH;
        download.up_priority = PRIORITY_LOW;
        download.stop();

        let part = download.to_part_file(1_700_000_000, Vec::new());
        let mut bytes = Vec::new();
        part.write(&mut bytes).unwrap();
        let parsed = PartFile::read(&mut std::io::Cursor::new(&bytes)).expect("parse part.met");
        let restored = Download::from_part_file(&parsed);

        assert_eq!(restored.down_priority, PRIORITY_HIGH);
        assert_eq!(restored.up_priority, PRIORITY_LOW);
        assert!(restored.is_stopped());
        assert_eq!(restored.state, STATE_STOPPED);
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

    fn unique_temp_dir(tag: &str) -> std::path::PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "lphant-queue-{tag}-{}-{n}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    fn sample_queue() -> DownloadQueue {
        let mut first = Download::new([0x11; 16], 1_000, vec![[0x22; 16], [0x33; 16]]);
        first.name = "first.bin".to_string();
        first.receive(100, 200);
        first.receive(500, 600);

        let mut second = Download::new([0x44; 16], 10, vec![[0x44; 16]]);
        second.name = "second.bin".to_string();
        second.receive(0, 10);

        let mut queue = DownloadQueue::new();
        queue.add(first);
        queue.add(second);
        queue
    }

    #[test]
    fn queue_round_trip_through_dir_preserves_gaps_hashes_and_data() {
        let dir = unique_temp_dir("round-trip");
        let queue = sample_queue();

        queue.save_to_dir(&dir, 1_700_000_000).unwrap();
        for name in ["001.part", "001.part.met", "002.part", "002.part.met"] {
            assert!(dir.join(name).exists(), "missing {name}");
        }

        // Data written after the first save must survive a re-save, and
        // re-saving must reuse the same stems instead of allocating new
        // pairs (no `003.*`).
        {
            let mut store = PartFileStore::open(dir.join("001.part")).unwrap();
            store.write_at(100, b"hello").unwrap();
        }
        queue.save_to_dir(&dir, 1_700_000_100).unwrap();
        assert!(!dir.join("003.part").exists());
        assert!(!dir.join("003.part.met").exists());

        let store = PartFileStore::open(dir.join("001.part")).unwrap();
        assert_eq!(store.len(), 1_000);

        let loaded = DownloadQueue::load_from_dir(&dir).unwrap();
        assert_eq!(loaded, queue);
        assert_eq!(loaded.get(0).unwrap().name, "first.bin");
        assert_eq!(
            loaded.get(0).unwrap().gaps.ranges(),
            &[(0, 100), (200, 500), (600, 1_000)]
        );
        assert_eq!(
            loaded.get(0).unwrap().chunk_hashes,
            vec![[0x22; 16], [0x33; 16]]
        );
        assert!(loaded.get(1).unwrap().is_complete());

        let mut store = PartFileStore::open(dir.join("001.part")).unwrap();
        assert_eq!(store.read_at(100, 5).unwrap(), b"hello");

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn load_skips_corrupt_pairs_and_uses_backup() {
        let dir = unique_temp_dir("corrupt");
        let queue = sample_queue();
        queue.save_to_dir(&dir, 1_700_000_000).unwrap();

        // First pair: corrupt the `.met` but keep a valid backup copy.
        let good_met = std::fs::read(dir.join("001.part.met")).unwrap();
        std::fs::write(dir.join("001.part.met.backup"), &good_met).unwrap();
        std::fs::write(dir.join("001.part.met"), b"garbage").unwrap();
        // Second pair: corrupt with no backup, so it is skipped.
        std::fs::write(dir.join("002.part.met"), b"garbage").unwrap();
        // A `.part` without any `.met` is ignored as well.
        std::fs::write(dir.join("003.part"), b"orphan").unwrap();

        let loaded = DownloadQueue::load_from_dir(&dir).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded.get(0), queue.get(0));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn load_deduplicates_part_pairs_with_the_same_hash() {
        let dir = unique_temp_dir("duplicates");
        let queue = sample_queue();
        queue.save_to_dir(&dir, 1_700_000_000).unwrap();
        // Simulate a second `.part`/`.part.met` pair for the same first hash.
        std::fs::copy(dir.join("001.part"), dir.join("003.part")).unwrap();
        std::fs::copy(dir.join("001.part.met"), dir.join("003.part.met")).unwrap();

        let loaded = DownloadQueue::load_from_dir(&dir).unwrap();
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded.get(0).unwrap().file_hash, [0x11; 16]);

        // Saving the deduplicated queue must not allocate a brand-new pair.
        loaded.save_to_dir(&dir, 1_700_000_100).unwrap();
        assert!(!dir.join("004.part").exists());
        assert!(!dir.join("004.part.met").exists());

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn save_to_dir_preallocates_new_part_and_preserves_resumed_data() {
        let dir = unique_temp_dir("prealloc");
        let mut download = Download::new([0x71; 16], 64 * 1024, vec![[0x72; 16]]);
        download.name = "prealloc.bin".into();
        let mut queue = DownloadQueue::new();
        queue.add(download);

        queue
            .save_to_dir_with_preallocate(&dir, 1_700_000_000, true)
            .unwrap();
        let part = dir.join("001.part");
        assert_eq!(std::fs::metadata(&part).unwrap().len(), 64 * 1024);
        {
            let mut store = PartFileStore::open(&part).unwrap();
            store.write_at(512, b"resume").unwrap();
        }

        // Re-saving a resumed queue keeps the same stem and existing bytes.
        queue
            .save_to_dir_with_preallocate(&dir, 1_700_000_100, true)
            .unwrap();
        assert!(!dir.join("002.part").exists());
        let mut store = PartFileStore::open(&part).unwrap();
        assert_eq!(store.len(), 64 * 1024);
        assert_eq!(store.read_at(512, 6).unwrap(), b"resume");
        drop(store);

        // Removing the pair releases the preallocated part and its metadata.
        std::fs::remove_file(&part).unwrap();
        std::fs::remove_file(dir.join("001.part.met")).unwrap();
        assert!(!part.exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn load_missing_dir_is_empty_and_truncated_part_reopens_gaps() {
        let missing = unique_temp_dir("missing");
        assert_eq!(
            DownloadQueue::load_from_dir(&missing).unwrap(),
            DownloadQueue::new()
        );

        let dir = unique_temp_dir("truncated");
        let queue = sample_queue();
        queue.save_to_dir(&dir, 1_700_000_000).unwrap();
        std::fs::File::create(dir.join("001.part"))
            .unwrap()
            .set_len(10)
            .unwrap();

        let loaded = DownloadQueue::load_from_dir(&dir).unwrap();
        assert_eq!(loaded.len(), 2);
        // Bytes past the truncated end are missing again.
        assert_eq!(loaded.get(0).unwrap().gaps.ranges(), &[(0, 1_000)]);
        assert_eq!(loaded.get(0).unwrap().progress_bytes(), 0);

        std::fs::remove_dir_all(&dir).ok();
    }
    #[test]
    fn comment_and_rating_round_trip_through_part_met() {
        let mut download = Download::new([0x11; 16], 1_000, vec![[0x22; 16]]);
        download.comment = "buen archivo".into();
        download.rating = 4;
        let part = download.to_part_file(1_700_000_000, Vec::new());
        let mut bytes = Vec::new();
        part.write(&mut bytes).unwrap();
        let parsed = PartFile::read(&mut std::io::Cursor::new(&bytes)).unwrap();
        let restored = Download::from_part_file(&parsed);
        assert_eq!(restored.comment, "buen archivo");
        assert_eq!(restored.rating, 4);
    }
}
