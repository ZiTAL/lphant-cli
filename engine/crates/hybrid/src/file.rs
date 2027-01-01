//! Shared file, range claims, dual hash verification and persistence for a
//! hybrid eDonkey + BitTorrent download.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use lphant_bittorrent::sha1::sha1;
use lphant_bittorrent::TorrentInfo;
use lphant_core::ed2k::PART_SIZE;
use lphant_core::gaps::GapList;
use lphant_core::md4::md4;
use lphant_core::partfile::set_len_preallocated;
use lphant_core::rate_limit::TokenBucket;
use lphant_ed2k::Download;
use lphant_ed2k::SharedDownload;

use crate::matching::match_confidence;

pub const BT_BLOCK_SIZE: u32 = 16 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HybridSource {
    Edk,
    Bt,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HybridSpec {
    pub name: String,
    pub size: u64,
    pub ed2k_hash: [u8; 16],
    pub bt_info_hash: [u8; 20],
    pub piece_length: u64,
    pub piece_hashes: Vec<[u8; 20]>,
    pub trackers: Vec<String>,
}

impl HybridSpec {
    /// Validates an eDonkey link (`ed2k://|file|name|size|hash|/`) against
    /// a single-file BitTorrent v1 torrent.
    pub fn from_link_and_torrent(link: &str, torrent: &TorrentInfo) -> Result<Self, String> {
        let (name, size, ed2k_hash) = lphant_core::ed2k::parse_link(link)?;
        Self::from_parts(name, size, ed2k_hash, torrent)
    }

    pub fn from_parts(
        name: String,
        size: u64,
        ed2k_hash: [u8; 16],
        torrent: &TorrentInfo,
    ) -> Result<Self, String> {
        if !torrent.single_file || torrent.files.len() != 1 {
            return Err("hybrid requires a single-file BitTorrent v1 torrent".to_string());
        }
        if size == 0 || size != torrent.total_length {
            return Err(format!(
                "size mismatch: eDonkey {size} bytes, torrent {} bytes",
                torrent.total_length
            ));
        }
        if match_confidence(&name, size, &torrent.name, torrent.total_length).is_none() {
            return Err(format!(
                "name mismatch: eDonkey {name:?}, torrent {:?}",
                torrent.name
            ));
        }
        let expected_pieces = size.div_ceil(torrent.piece_length) as usize;
        if torrent.piece_length == 0 || torrent.pieces.len() != expected_pieces {
            return Err("torrent piece count does not match its size".to_string());
        }
        Ok(Self {
            name: torrent.name.clone(),
            size,
            ed2k_hash,
            bt_info_hash: torrent.info_hash,
            piece_length: torrent.piece_length,
            piece_hashes: torrent.pieces.clone(),
            trackers: torrent.trackers.clone(),
        })
    }

    pub fn chunk_count(&self) -> usize {
        if self.size == 0 {
            0
        } else {
            self.size.div_ceil(PART_SIZE) as usize
        }
    }

    pub fn piece_count(&self) -> usize {
        self.piece_hashes.len()
    }

    pub fn chunk_range(&self, index: usize) -> (u64, u64) {
        let start = index as u64 * PART_SIZE;
        (start, (start + PART_SIZE).min(self.size))
    }

    pub fn piece_range(&self, index: usize) -> (u64, u64) {
        let start = index as u64 * self.piece_length;
        (start, (start + self.piece_length).min(self.size))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HybridStats {
    pub progress_bytes: u64,
    pub total_bytes: u64,
    pub edk_bytes: u64,
    pub bt_bytes: u64,
    pub edk_chunks_verified: usize,
    pub edk_chunks_total: usize,
    pub bt_pieces_verified: usize,
    pub bt_pieces_total: usize,
    pub complete: bool,
    pub error: Option<String>,
}

struct HybridState {
    file: File,
    missing: GapList,
    claimed_bt: GapList,
    edk_verified: Vec<bool>,
    bt_verified: Vec<bool>,
    chunk_hashes: Vec<Option<[u8; 16]>>,
    edk_bytes: u64,
    bt_bytes: u64,
    complete: bool,
    error: Option<String>,
}

pub struct HybridFile {
    spec: HybridSpec,
    path: PathBuf,
    state: Mutex<HybridState>,
    write_limiter: Mutex<Option<Arc<TokenBucket>>>,
}

impl HybridFile {
    pub fn open(spec: HybridSpec, path: impl AsRef<Path>) -> io::Result<Arc<Self>> {
        Self::open_with_preallocate(spec, path, false)
    }

    /// Like [`Self::open`], optionally preallocating a newly created shared
    /// file to its full size. Existing files (resume/fastresume) are never
    /// reallocated or rewritten; only a mismatched length is adjusted.
    pub fn open_with_preallocate(
        spec: HybridSpec,
        path: impl AsRef<Path>,
        preallocate: bool,
    ) -> io::Result<Arc<Self>> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let (file, created) = match OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => (file, true),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                let file = OpenOptions::new()
                    .read(true)
                    .write(true)
                    .create(true)
                    .truncate(false)
                    .open(&path)?;
                (file, false)
            }
            Err(error) => return Err(error),
        };
        if created {
            set_len_preallocated(&file, spec.size, preallocate)?;
        } else if file.metadata()?.len() != spec.size {
            file.set_len(spec.size)?;
        }
        let chunk_count = spec.chunk_count();
        let mut chunk_hashes = vec![None; chunk_count];
        if chunk_count == 1 {
            chunk_hashes[0] = Some(spec.ed2k_hash);
        }
        let mut state = HybridState {
            file,
            missing: GapList::new(),
            claimed_bt: GapList::new(),
            edk_verified: vec![false; chunk_count],
            bt_verified: vec![false; spec.piece_count()],
            chunk_hashes,
            edk_bytes: 0,
            bt_bytes: 0,
            complete: false,
            error: None,
        };
        state.missing.add(0, spec.size);
        let hybrid = Arc::new(Self {
            spec,
            path,
            state: Mutex::new(state),
            write_limiter: Mutex::new(None),
        });
        hybrid.load_state();
        {
            let state = hybrid.lock_state();
            let _ = hybrid.save_state_locked(&state);
        }
        Ok(hybrid)
    }

    /// Reads the sidecar metadata written by [`Self::open`] and returns the
    /// stored spec so a session can restore the hybrid after a restart.
    pub fn load_spec(part_path: &Path) -> Option<HybridSpec> {
        let mut state_path = part_path.as_os_str().to_owned();
        state_path.push(".hybrid.state");
        let body = fs::read_to_string(PathBuf::from(state_path)).ok()?;
        parse_state(&body).map(|parsed| parsed.spec)
    }

    /// Attaches the session-wide disk-write budget shared with eDonkey
    /// downloads. Both eDonkey and BitTorrent hybrid writes consume it.
    pub fn set_write_limiter(&self, limiter: Arc<TokenBucket>) {
        *self
            .write_limiter
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(limiter);
    }

    pub fn spec(&self) -> &HybridSpec {
        &self.spec
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn state_path(&self) -> PathBuf {
        self.sidecar_path()
    }

    pub fn stats(&self) -> HybridStats {
        let state = self.lock_state();
        HybridStats {
            progress_bytes: self.spec.size.saturating_sub(state.missing.covered_bytes()),
            total_bytes: self.spec.size,
            edk_bytes: state.edk_bytes,
            bt_bytes: state.bt_bytes,
            edk_chunks_verified: state.edk_verified.iter().filter(|done| **done).count(),
            edk_chunks_total: state.edk_verified.len(),
            bt_pieces_verified: state.bt_verified.iter().filter(|done| **done).count(),
            bt_pieces_total: state.bt_verified.len(),
            complete: state.complete,
            error: state.error.clone(),
        }
    }

    pub fn is_complete(&self) -> bool {
        self.lock_state().complete
    }

    pub fn error(&self) -> Option<String> {
        self.lock_state().error.clone()
    }

    pub fn progress_bytes(&self) -> u64 {
        let state = self.lock_state();
        self.spec.size.saturating_sub(state.missing.covered_bytes())
    }

    pub fn is_bt_piece_verified(&self, index: usize) -> bool {
        self.lock_state()
            .bt_verified
            .get(index)
            .copied()
            .unwrap_or(false)
    }

    pub fn read_at(&self, offset: u64, len: usize) -> io::Result<Vec<u8>> {
        let end = offset
            .checked_add(len as u64)
            .filter(|end| *end <= self.spec.size)
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "read outside hybrid file")
            })?;
        let _ = end;
        let mut state = self.lock_state();
        read_file(&mut state.file, offset, len)
    }

    pub fn write_source(&self, source: HybridSource, offset: u64, data: &[u8]) -> io::Result<()> {
        if data.is_empty() {
            return Ok(());
        }
        let end = offset
            .checked_add(data.len() as u64)
            .filter(|end| *end <= self.spec.size)
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "write outside hybrid file")
            })?;
        let limiter = self
            .write_limiter
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        if let Some(limiter) = limiter {
            let pending = {
                let state = self.lock_state();
                if let Some(error) = &state.error {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, error.clone()));
                }
                state
                    .missing
                    .ranges()
                    .iter()
                    .filter_map(|&(gap_start, gap_end)| {
                        let start = gap_start.max(offset);
                        let finish = gap_end.min(end);
                        if start < finish {
                            Some(finish - start)
                        } else {
                            None
                        }
                    })
                    .sum::<u64>()
            };
            if pending == 0 {
                return Ok(());
            }
            limiter.acquire(pending);
        }
        let mut state = self.lock_state();
        if let Some(error) = &state.error {
            return Err(io::Error::new(io::ErrorKind::InvalidData, error.clone()));
        }
        // Only write bytes still missing: this preserves already-received
        // bytes from the other network when a larger protocol block overlaps.
        let mut segments = Vec::new();
        for &(gap_start, gap_end) in state.missing.ranges() {
            let start = gap_start.max(offset);
            let finish = gap_end.min(end);
            if start < finish {
                segments.push((start, finish));
            }
        }
        if segments.is_empty() {
            return Ok(());
        }
        let mut written = 0u64;
        for (start, finish) in segments {
            let from = (start - offset) as usize;
            let to = (finish - offset) as usize;
            write_file(&mut state.file, start, &data[from..to])?;
            state.missing.fill(start, finish);
            written += finish - start;
        }
        match source {
            HybridSource::Edk => state.edk_bytes = state.edk_bytes.saturating_add(written),
            HybridSource::Bt => state.bt_bytes = state.bt_bytes.saturating_add(written),
        }
        let result = self.verify_units_locked(&mut state, offset, end);
        if result.is_ok() {
            self.update_complete_locked(&mut state);
            let _ = self.save_state_locked(&state);
        }
        result
    }

    pub fn write_bt_block(&self, piece_index: u32, begin: u32, data: &[u8]) -> io::Result<()> {
        let index = piece_index as usize;
        let (piece_start, piece_end) = self.spec.piece_range(index);
        if index >= self.spec.piece_count() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "piece out of range",
            ));
        }
        let block_len = data.len() as u64;
        let block_start = piece_start + begin as u64;
        let block_end = block_start
            .checked_add(block_len)
            .filter(|end| *end <= piece_end)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "block outside piece"))?;
        let result = self.write_source(HybridSource::Bt, block_start, data);
        {
            let mut state = self.lock_state();
            state.claimed_bt.fill(block_start, block_end);
        }
        result
    }

    pub fn release_bt_claim(&self, piece_index: u32, begin: u32, len: u32) {
        let (piece_start, _) = self.spec.piece_range(piece_index as usize);
        let start = piece_start + begin as u64;
        let end = start.saturating_add(len as u64);
        self.lock_state().claimed_bt.fill(start, end);
    }

    /// Claims the next missing 16 KiB block not already received or claimed by
    /// the other network. The caller must either call [`Self::write_bt_block`]
    /// or [`Self::release_bt_claim`] for the returned range.
    pub fn next_bt_work(&self) -> Option<(u32, u32, u32)> {
        self.next_bt_work_for(|_| true)
    }

    pub fn next_bt_work_for(
        &self,
        mut has_piece: impl FnMut(usize) -> bool,
    ) -> Option<(u32, u32, u32)> {
        let mut state = self.lock_state();
        if state.complete || state.error.is_some() {
            return None;
        }
        for piece in 0..self.spec.piece_count() {
            if state.bt_verified[piece] || !has_piece(piece) {
                continue;
            }
            let (piece_start, piece_end) = self.spec.piece_range(piece);
            let mut begin = 0u32;
            while begin < (piece_end - piece_start) as u32 {
                let remaining = (piece_end - piece_start) as u32 - begin;
                let len = BT_BLOCK_SIZE.min(remaining);
                let block_start = piece_start + begin as u64;
                let block_end = block_start + len as u64;
                if state.missing.intersects(block_start, block_end)
                    && !state.claimed_bt.intersects(block_start, block_end)
                {
                    state.claimed_bt.add(block_start, block_end);
                    return Some((piece as u32, begin, len));
                }
                begin += len;
            }
        }
        None
    }

    pub fn set_chunk_hashes(&self, hashes: &[[u8; 16]]) {
        let mut state = self.lock_state();
        if hashes.len() != self.spec.chunk_count() {
            state.error = Some(format!(
                "eDonkey hashset has {} chunks, expected {}",
                hashes.len(),
                self.spec.chunk_count()
            ));
            return;
        }
        for (slot, hash) in state.chunk_hashes.iter_mut().zip(hashes) {
            *slot = Some(*hash);
        }
        let result = self.verify_units_locked(&mut state, 0, self.spec.size);
        if result.is_ok() {
            self.update_complete_locked(&mut state);
            let _ = self.save_state_locked(&state);
        }
    }

    /// Copies the received-byte ranges into an eDonkey [`Download`] gap list.
    pub fn sync_download_state(&self, download: &mut Download) {
        self.sync_download(download);
    }

    fn sync_download(&self, download: &mut Download) {
        let state = self.lock_state();
        let mut cursor = 0u64;
        for &(start, end) in state.missing.ranges() {
            if cursor < start {
                download.gaps.fill(cursor, start);
            }
            cursor = end.max(cursor);
        }
        if cursor < self.spec.size {
            download.gaps.fill(cursor, self.spec.size);
        }
        if state.chunk_hashes.iter().all(Option::is_some) {
            download.chunk_hashes = state
                .chunk_hashes
                .iter()
                .map(|hash| hash.expect("checked"))
                .collect();
        }
    }

    fn verify_units_locked(
        &self,
        state: &mut HybridState,
        range_start: u64,
        range_end: u64,
    ) -> io::Result<()> {
        if range_start >= range_end {
            return Ok(());
        }
        let last = range_end - 1;
        let first_chunk = (range_start / PART_SIZE) as usize;
        let last_chunk = (last / PART_SIZE) as usize;
        for index in first_chunk..=last_chunk.min(state.edk_verified.len().saturating_sub(1)) {
            if state.edk_verified[index] {
                continue;
            }
            let Some(expected) = state.chunk_hashes[index] else {
                continue;
            };
            let (start, end) = self.spec.chunk_range(index);
            if state.missing.intersects(start, end) {
                continue;
            }
            let data = read_file(&mut state.file, start, (end - start) as usize)?;
            if md4(&data) != expected {
                let message = format!("eDonkey chunk {index} hash mismatch in hybrid file");
                state.error = Some(message.clone());
                state.complete = false;
                return Err(io::Error::new(io::ErrorKind::InvalidData, message));
            }
            state.edk_verified[index] = true;
        }

        let first_piece = (range_start / self.spec.piece_length) as usize;
        let last_piece = (last / self.spec.piece_length) as usize;
        for index in first_piece..=last_piece.min(state.bt_verified.len().saturating_sub(1)) {
            if state.bt_verified[index] {
                continue;
            }
            let (start, end) = self.spec.piece_range(index);
            if state.missing.intersects(start, end) {
                continue;
            }
            let data = read_file(&mut state.file, start, (end - start) as usize)?;
            if sha1(&data) != self.spec.piece_hashes[index] {
                let message = format!("BitTorrent piece {index} hash mismatch in hybrid file");
                state.error = Some(message.clone());
                state.complete = false;
                return Err(io::Error::new(io::ErrorKind::InvalidData, message));
            }
            state.bt_verified[index] = true;
        }
        Ok(())
    }

    fn update_complete_locked(&self, state: &mut HybridState) {
        let all_pieces = state.bt_verified.iter().all(|done| *done);
        let all_known_chunks = state
            .chunk_hashes
            .iter()
            .zip(state.edk_verified.iter())
            .all(|(hash, done)| hash.is_none() || *done);
        state.complete =
            state.error.is_none() && state.missing.is_empty() && all_pieces && all_known_chunks;
    }

    fn sidecar_path(&self) -> PathBuf {
        let mut value = self.path.as_os_str().to_owned();
        value.push(".hybrid.state");
        PathBuf::from(value)
    }

    fn save_state_locked(&self, state: &HybridState) -> io::Result<()> {
        let chunks: String = state
            .edk_verified
            .iter()
            .map(|done| if *done { '1' } else { '0' })
            .collect();
        let pieces: String = state
            .bt_verified
            .iter()
            .map(|done| if *done { '1' } else { '0' })
            .collect();
        let piece_hashes: String = self
            .spec
            .piece_hashes
            .iter()
            .map(|hash| hex(hash))
            .collect();
        let trackers = self
            .spec
            .trackers
            .iter()
            .map(|value| hex(value.as_bytes()))
            .collect::<Vec<_>>()
            .join(",");
        let body = format!(
            "LPHHYB2\nname={}\nsize={}\nedk={}\nbt={}\npiece_length={}\npiece_hashes={}\ntrackers={}\nchunks={}\npieces={}\n",
            hex(self.spec.name.as_bytes()),
            self.spec.size,
            hex(&self.spec.ed2k_hash),
            hex(&self.spec.bt_info_hash),
            self.spec.piece_length,
            piece_hashes,
            trackers,
            chunks,
            pieces
        );
        let path = self.sidecar_path();
        let tmp = path.with_extension("state.tmp");
        fs::write(&tmp, body)?;
        fs::rename(&tmp, &path)
    }

    fn load_state(&self) {
        let Ok(body) = fs::read_to_string(self.sidecar_path()) else {
            return;
        };
        let Some(parsed) = parse_state(&body) else {
            return;
        };
        if parsed.spec != self.spec {
            return;
        }
        let Ok(chunk_bits) = parsed
            .chunks
            .chars()
            .map(|ch| match ch {
                '0' => Ok(false),
                '1' => Ok(true),
                _ => Err(()),
            })
            .collect::<Result<Vec<_>, _>>()
        else {
            return;
        };
        let Ok(piece_bits) = parsed
            .pieces
            .chars()
            .map(|ch| match ch {
                '0' => Ok(false),
                '1' => Ok(true),
                _ => Err(()),
            })
            .collect::<Result<Vec<_>, _>>()
        else {
            return;
        };
        let mut state = self.lock_state();
        if chunk_bits.len() != state.edk_verified.len()
            || piece_bits.len() != state.bt_verified.len()
        {
            return;
        }
        state.edk_verified = chunk_bits;
        state.bt_verified = piece_bits;
        for index in 0..state.edk_verified.len() {
            if state.edk_verified[index] {
                let (start, end) = self.spec.chunk_range(index);
                state.missing.fill(start, end);
            }
        }
        for index in 0..state.bt_verified.len() {
            if state.bt_verified[index] {
                let (start, end) = self.spec.piece_range(index);
                state.missing.fill(start, end);
            }
        }
        self.update_complete_locked(&mut state);
    }

    fn lock_state(&self) -> MutexGuard<'_, HybridState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl SharedDownload for HybridFile {
    fn size(&self) -> u64 {
        self.spec.size
    }

    fn write_from_edk(&self, offset: u64, data: &[u8]) -> io::Result<()> {
        self.write_source(HybridSource::Edk, offset, data)
    }

    fn read_at(&self, offset: u64, len: usize) -> io::Result<Vec<u8>> {
        HybridFile::read_at(self, offset, len)
    }

    fn set_chunk_hashes(&self, hashes: &[[u8; 16]]) {
        HybridFile::set_chunk_hashes(self, hashes);
    }

    fn sync_download(&self, download: &mut Download) {
        HybridFile::sync_download(self, download);
    }

    fn error(&self) -> Option<String> {
        HybridFile::error(self)
    }
}

fn read_file(file: &mut File, offset: u64, len: usize) -> io::Result<Vec<u8>> {
    file.seek(SeekFrom::Start(offset))?;
    let mut buffer = vec![0u8; len];
    file.read_exact(&mut buffer)?;
    Ok(buffer)
}

fn write_file(file: &mut File, offset: u64, data: &[u8]) -> io::Result<()> {
    file.seek(SeekFrom::Start(offset))?;
    file.write_all(data)
}

struct ParsedState {
    spec: HybridSpec,
    chunks: String,
    pieces: String,
}

fn parse_state(body: &str) -> Option<ParsedState> {
    let mut lines = body.lines();
    if lines.next() != Some("LPHHYB2") {
        return None;
    }
    let mut fields = std::collections::HashMap::new();
    for line in lines {
        if let Some((key, value)) = line.split_once('=') {
            fields.insert(key.to_string(), value.to_string());
        }
    }
    let name = String::from_utf8(hex_decode(fields.get("name")?)?).ok()?;
    let size: u64 = fields.get("size")?.parse().ok()?;
    let edk_bytes = hex_decode(fields.get("edk")?)?;
    let ed2k_hash: [u8; 16] = edk_bytes.try_into().ok()?;
    let bt_bytes = hex_decode(fields.get("bt")?)?;
    let bt_info_hash: [u8; 20] = bt_bytes.try_into().ok()?;
    let piece_length: u64 = fields.get("piece_length")?.parse().ok()?;
    let piece_hashes_hex = fields.get("piece_hashes")?;
    if !piece_hashes_hex.is_empty() && !piece_hashes_hex.len().is_multiple_of(40) {
        return None;
    }
    let mut piece_hashes = Vec::new();
    let mut cursor = 0;
    while cursor < piece_hashes_hex.len() {
        let decoded = hex_decode(&piece_hashes_hex[cursor..cursor + 40])?;
        piece_hashes.push(<[u8; 20]>::try_from(decoded).ok()?);
        cursor += 40;
    }
    let mut trackers = Vec::new();
    if let Some(encoded) = fields.get("trackers") {
        if !encoded.is_empty() {
            for entry in encoded.split(',') {
                if !entry.is_empty() {
                    trackers.push(String::from_utf8(hex_decode(entry)?).ok()?);
                }
            }
        }
    } else if let Some(encoded) = fields.get("announce") {
        if !encoded.is_empty() {
            trackers.push(String::from_utf8(hex_decode(encoded)?).ok()?);
        }
    }
    let chunks = fields.get("chunks")?.clone();
    let pieces = fields.get("pieces")?.clone();
    Some(ParsedState {
        spec: HybridSpec {
            name,
            size,
            ed2k_hash,
            bt_info_hash,
            piece_length,
            piece_hashes,
            trackers,
        },
        chunks,
        pieces,
    })
}

fn hex_decode(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let mut bytes = Vec::with_capacity(text.len() / 2);
    let chars: Vec<char> = text.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        let hi = chars[index].to_digit(16)? as u8;
        let lo = chars[index + 1].to_digit(16)? as u8;
        bytes.push((hi << 4) | lo);
        index += 2;
    }
    Some(bytes)
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use lphant_bittorrent::torrent::{TorrentFile, TorrentInfo};

    fn temp_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "lphant-hybrid-{tag}-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    fn torrent_for(
        name: &str,
        data: &[u8],
        piece_length: u64,
        announce: Option<&str>,
    ) -> TorrentInfo {
        let piece_hashes: Vec<[u8; 20]> = data.chunks(piece_length as usize).map(sha1).collect();
        TorrentInfo {
            announce: announce.map(str::to_string),
            trackers: announce
                .filter(|value| !value.is_empty())
                .map(|value| vec![value.to_string()])
                .unwrap_or_default(),
            info_hash: [0x42; 20],
            name: name.to_string(),
            piece_length,
            pieces: piece_hashes,
            total_length: data.len() as u64,
            files: vec![TorrentFile {
                path: name.to_string(),
                length: data.len() as u64,
            }],
            single_file: true,
        }
    }

    fn data_of_len(len: usize) -> Vec<u8> {
        (0..len).map(|index| (index * 37 + 11) as u8).collect()
    }

    #[test]
    fn spec_validates_single_file_size_and_name() {
        let data = data_of_len(64 * 1024);
        let mut torrent = torrent_for("file.bin", &data, 16 * 1024, None);
        let hash = md4(&data);
        assert!(
            HybridSpec::from_parts("file.bin".into(), data.len() as u64, hash, &torrent).is_ok()
        );
        assert!(
            HybridSpec::from_parts("File-bin".into(), data.len() as u64, hash, &torrent).is_ok()
        );
        assert!(
            HybridSpec::from_parts("file.bin".into(), data.len() as u64 + 1, hash, &torrent)
                .is_err()
        );
        assert!(
            HybridSpec::from_parts("other.bin".into(), data.len() as u64, hash, &torrent).is_err()
        );
        torrent.single_file = false;
        assert!(
            HybridSpec::from_parts("file.bin".into(), data.len() as u64, hash, &torrent).is_err()
        );
    }

    #[test]
    fn shared_file_cross_verifies_both_networks() {
        let data = data_of_len(64 * 1024);
        let path = temp_path("cross");
        let torrent = torrent_for("file.bin", &data, 16 * 1024, None);
        let spec =
            HybridSpec::from_parts("file.bin".into(), data.len() as u64, md4(&data), &torrent)
                .unwrap();
        let file = HybridFile::open(spec, &path).unwrap();

        file.write_source(HybridSource::Edk, 0, &data[..32 * 1024])
            .unwrap();
        let stats = file.stats();
        assert_eq!(stats.bt_pieces_verified, 2);
        assert_eq!(stats.edk_chunks_verified, 0);
        assert!(!stats.complete);

        // Duplicate bytes from the other network are ignored, not counted.
        file.write_source(HybridSource::Bt, 0, &data[..16 * 1024])
            .unwrap();
        assert_eq!(file.stats().bt_bytes, 0);

        let mut written = 32 * 1024usize;
        while written < data.len() {
            let (piece, begin, len) = file.next_bt_work().unwrap();
            let piece_start = piece as usize * 16 * 1024;
            let offset = piece_start + begin as usize;
            assert_eq!(offset, written);
            file.write_bt_block(piece, begin, &data[offset..offset + len as usize])
                .unwrap();
            written += len as usize;
        }
        let stats = file.stats();
        assert!(stats.complete);
        assert_eq!(stats.edk_chunks_verified, 1);
        assert_eq!(stats.bt_pieces_verified, 4);
        assert_eq!(stats.progress_bytes, data.len() as u64);
        assert_eq!(stats.edk_bytes, 32 * 1024);
        assert_eq!(stats.bt_bytes, 32 * 1024);
        assert_eq!(std::fs::read(&path).unwrap(), data);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(file.state_path());
    }

    #[test]
    fn shared_file_detects_hash_mismatch() {
        let good = data_of_len(64 * 1024);
        let mut bad = good.clone();
        bad[40_000] ^= 0xFF;
        let path = temp_path("mismatch");
        let torrent = torrent_for("file.bin", &good, 16 * 1024, None);
        let spec =
            HybridSpec::from_parts("file.bin".into(), good.len() as u64, md4(&good), &torrent)
                .unwrap();
        let file = HybridFile::open(spec, &path).unwrap();
        file.write_source(HybridSource::Edk, 0, &good[..32 * 1024])
            .unwrap();
        assert!(file.error().is_none());
        assert!(file
            .write_bt_block(2, 0, &bad[32 * 1024..48 * 1024])
            .is_err());
        assert!(file.error().is_some());
        assert!(!file.is_complete());
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(file.state_path());
    }

    #[test]
    fn shared_file_detects_edk_chunk_mismatch() {
        let edk_data = data_of_len(64 * 1024);
        let bt_data: Vec<u8> = (0..64 * 1024).map(|index| (index * 13 + 1) as u8).collect();
        let path = temp_path("edk-mismatch");
        let torrent = torrent_for("file.bin", &bt_data, 16 * 1024, None);
        let spec = HybridSpec::from_parts(
            "file.bin".into(),
            edk_data.len() as u64,
            md4(&edk_data),
            &torrent,
        )
        .unwrap();
        let file = HybridFile::open(spec, &path).unwrap();
        for piece in 0..4u32 {
            let start = piece as usize * 16 * 1024;
            let result = file.write_bt_block(piece, 0, &bt_data[start..start + 16 * 1024]);
            if piece == 3 {
                assert!(result.is_err());
            } else {
                result.unwrap();
            }
        }
        assert!(file.error().is_some());
        assert!(!file.is_complete());
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(file.state_path());
    }

    #[test]
    fn shared_file_resumes_verified_units_from_sidecar() {
        let data = data_of_len(64 * 1024);
        let path = temp_path("resume");
        let torrent = torrent_for("file.bin", &data, 16 * 1024, None);
        let spec =
            HybridSpec::from_parts("file.bin".into(), data.len() as u64, md4(&data), &torrent)
                .unwrap();
        let file = HybridFile::open(spec.clone(), &path).unwrap();
        file.write_source(HybridSource::Edk, 0, &data[..32 * 1024])
            .unwrap();
        let state_path = file.state_path();
        drop(file);

        let reopened = HybridFile::open(spec, &path).unwrap();
        let stats = reopened.stats();
        assert_eq!(stats.progress_bytes, 32 * 1024);
        assert_eq!(stats.bt_pieces_verified, 2);
        for piece in 2..4u32 {
            let start = piece as usize * 16 * 1024;
            reopened
                .write_bt_block(piece, 0, &data[start..start + 16 * 1024])
                .unwrap();
        }
        assert!(reopened.is_complete());
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(state_path);
    }

    #[test]
    fn preallocated_hybrid_file_creates_resumes_and_deletes_cleanly() {
        let data = data_of_len(64 * 1024);
        let path = temp_path("prealloc");
        let torrent = torrent_for("file.bin", &data, 16 * 1024, None);
        let spec =
            HybridSpec::from_parts("file.bin".into(), data.len() as u64, md4(&data), &torrent)
                .unwrap();
        let file = HybridFile::open_with_preallocate(spec.clone(), &path, true).unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 64 * 1024);
        file.write_source(HybridSource::Edk, 0, &data[..32 * 1024])
            .unwrap();
        let state_path = file.state_path();
        drop(file);

        let reopened = HybridFile::open_with_preallocate(spec, &path, true).unwrap();
        assert_eq!(reopened.stats().progress_bytes, 32 * 1024);
        while let Some((piece, begin, len)) = reopened.next_bt_work() {
            let offset = piece as usize * 16 * 1024 + begin as usize;
            reopened
                .write_bt_block(piece, begin, &data[offset..offset + len as usize])
                .unwrap();
        }
        assert!(reopened.is_complete());
        assert_eq!(std::fs::read(&path).unwrap(), data);
        drop(reopened);

        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(&state_path).unwrap();
        assert!(!path.exists());
    }

    #[test]
    fn bt_blocks_are_claimed_once_until_written() {
        let data = data_of_len(32 * 1024);
        let path = temp_path("claims");
        let torrent = torrent_for("file.bin", &data, 16 * 1024, None);
        let spec =
            HybridSpec::from_parts("file.bin".into(), data.len() as u64, md4(&data), &torrent)
                .unwrap();
        let file = HybridFile::open(spec, &path).unwrap();
        let (first_piece, first_begin, first_len) = file.next_bt_work().unwrap();
        let (second_piece, second_begin, second_len) = file.next_bt_work().unwrap();
        assert_ne!((first_piece, first_begin), (second_piece, second_begin));
        assert_eq!(first_len, BT_BLOCK_SIZE);
        assert_eq!(second_len, BT_BLOCK_SIZE);
        file.release_bt_claim(first_piece, first_begin, first_len);
        file.release_bt_claim(second_piece, second_begin, second_len);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(file.state_path());
    }

    #[test]
    fn sync_download_reports_only_missing_ranges() {
        let data = data_of_len(64 * 1024);
        let path = temp_path("sync");
        let torrent = torrent_for("file.bin", &data, 16 * 1024, None);
        let spec =
            HybridSpec::from_parts("file.bin".into(), data.len() as u64, md4(&data), &torrent)
                .unwrap();
        let file = HybridFile::open(spec, &path).unwrap();
        file.write_source(HybridSource::Edk, 0, &data[..32 * 1024])
            .unwrap();
        let mut download = Download::new(md4(&data), data.len() as u64, vec![md4(&data)]);
        <HybridFile as SharedDownload>::sync_download(&file, &mut download);
        assert_eq!(download.gaps.ranges(), &[(32 * 1024, 64 * 1024)]);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(file.state_path());
    }

    #[test]
    fn both_networks_consume_shared_write_budget() {
        let data = data_of_len(64 * 1024);
        let path = temp_path("write-budget");
        let torrent = torrent_for("file.bin", &data, 16 * 1024, None);
        let spec =
            HybridSpec::from_parts("file.bin".into(), data.len() as u64, md4(&data), &torrent)
                .unwrap();
        let file = HybridFile::open(spec, &path).unwrap();
        let limiter = Arc::new(TokenBucket::new(Some(10 * 1024 * 1024)));
        file.set_write_limiter(Arc::clone(&limiter));
        file.write_source(HybridSource::Edk, 0, &data[..32 * 1024])
            .unwrap();
        assert_eq!(limiter.consumed_bytes(), 32 * 1024);
        // Duplicate bytes already present from the other network do not
        // consume write budget.
        file.write_source(HybridSource::Bt, 0, &data[..16 * 1024])
            .unwrap();
        assert_eq!(limiter.consumed_bytes(), 32 * 1024);
        while let Some((piece, begin, len)) = file.next_bt_work() {
            let offset = piece as usize * 16 * 1024 + begin as usize;
            file.write_bt_block(piece, begin, &data[offset..offset + len as usize])
                .unwrap();
        }
        assert!(file.is_complete());
        assert_eq!(limiter.consumed_bytes(), 64 * 1024);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(file.state_path());
    }
}
