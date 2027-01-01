//! Sequential block downloader for a single eDonkey peer.

use std::io::{self, Read};
use std::time::{Duration, Instant};

use flate2::read::ZlibDecoder;
use lphant_core::gaps::GapList;
use lphant_core::md4::md4;
use lphant_core::partfile::BlockStore;

use crate::client::{
    parse_file_description, AcceptUploadRequest, BlockRequest, BlockRequestI64, ClientHello,
    CompressedPart, CompressedPartI64, FileStatus, HashSetRequest, HashSetResponse, HelloInfo,
    SendingPart, SendingPartI64, SetRequestFileId, Source, SourcesRequest, SourcesResult,
    StartUploadRequest,
};
use crate::connection::Connection;
use crate::download::Download;
use crate::packet::Packet;
use crate::protocol::{ClientCommand, ClientCommandExt, ProtocolType, BLOCK_SIZE};

/// Maximum time to stay connected while waiting in a peer's upload queue.
const PEER_QUEUE_WAIT_MAX: Duration = Duration::from_secs(300);

/// Requests the file from a peer and writes the received blocks into `store`.
/// Returns the number of chunks that were fetched in this call.
pub fn download_from_peer(
    connection: &mut Connection,
    download: &mut Download,
    store: &mut dyn BlockStore,
) -> io::Result<usize> {
    download_from_peer_with_progress(connection, download, store, |_| {})
}

/// Like [`download_from_peer`], calling `on_chunk` after every verified
/// chunk so a background transfer can publish progress.
pub fn download_from_peer_with_progress(
    connection: &mut Connection,
    download: &mut Download,
    store: &mut dyn BlockStore,
    on_chunk: impl FnMut(&Download),
) -> io::Result<usize> {
    download_from_peer_cancellable(connection, download, store, on_chunk, || false)
}

/// Like [`download_from_peer_with_progress`], aborting with
/// `ErrorKind::Interrupted` as soon as `should_stop` returns true (checked
/// between blocks).
pub fn download_from_peer_cancellable(
    connection: &mut Connection,
    download: &mut Download,
    store: &mut dyn BlockStore,
    on_chunk: impl FnMut(&Download),
    should_stop: impl Fn() -> bool,
) -> io::Result<usize> {
    // Real eMule/aMule peers expect a client-to-client Hello first.
    let hello = ClientHello {
        user_hash: md4(b"lphant-engine"),
        user_id: 0,
        tcp_port: 4662,
        user_name: "lphant-engine".to_string(),
        udp_port: 0,
        server_ip: 0,
        server_port: 0,
        response: false,
    };
    download_from_peer_cancellable_with_hello(
        connection,
        download,
        store,
        hello,
        on_chunk,
        should_stop,
    )
}

/// Performs the peer handshake (`Hello`, file status, hashset, upload slot)
/// so the connection can subsequently download individual chunks.
pub fn prepare_peer_download(
    connection: &mut Connection,
    download: &mut Download,
    hello: ClientHello,
    should_stop: &dyn Fn() -> bool,
) -> io::Result<()> {
    let mut ignore_sources = |_: Vec<Source>| {};
    prepare_peer_download_with_sources(
        connection,
        download,
        hello,
        should_stop,
        &mut ignore_sources,
    )
    .map(|_| ())
}

/// Details reported while a peer is waiting in its upload queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueuedPeerInfo {
    pub rank: u16,
    /// Whether the peer reports at least one locally missing chunk, derived
    /// from `FileStatus`. Unknown/empty chunk maps count as useful.
    pub has_useful_chunks: bool,
}

/// Result of preparing a peer download. `Queued` is only returned when the
/// caller's queue callback requested a deferral (A4AF swap); otherwise the
/// function keeps waiting for the upload slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrepareOutcome {
    Ready(u32),
    Queued {
        exchange_version: u32,
        queued: QueuedPeerInfo,
    },
}

/// Like [`prepare_peer_download`], also negotiating eMule SourceExchange
/// and forwarding any `SourcesResult` received during the handshake.
pub fn prepare_peer_download_with_sources(
    connection: &mut Connection,
    download: &mut Download,
    hello: ClientHello,
    should_stop: &dyn Fn() -> bool,
    on_sources: &mut dyn FnMut(Vec<Source>),
) -> io::Result<u32> {
    let mut never_defer = |_: QueuedPeerInfo| false;
    match prepare_peer_download_with_queue_callback(
        connection,
        download,
        hello,
        should_stop,
        on_sources,
        &mut never_defer,
    )? {
        PrepareOutcome::Ready(version) => Ok(version),
        PrepareOutcome::Queued { .. } => Err(io::Error::other(
            "unexpected queued outcome without callback deferral",
        )),
    }
}

/// Like [`prepare_peer_download_with_sources`], allowing the caller to
/// defer while queued (A4AF). `on_queued` returns `true` to stop waiting for
/// the current file and return `PrepareOutcome::Queued`; `false` keeps the
/// historical queue-wait behavior.
pub fn prepare_peer_download_with_queue_callback(
    connection: &mut Connection,
    download: &mut Download,
    hello: ClientHello,
    should_stop: &dyn Fn() -> bool,
    on_sources: &mut dyn FnMut(Vec<Source>),
    on_queued: &mut dyn FnMut(QueuedPeerInfo) -> bool,
) -> io::Result<PrepareOutcome> {
    if should_stop() {
        return Err(cancelled());
    }
    connection.send(&hello.to_packet())?;
    let hello_answer = wait_for_hello_answer(connection)?;
    let exchange_version = hello_answer.source_exchange_version();
    if exchange_version >= 1 {
        connection.send(
            &SourcesRequest {
                file_hash: download.file_hash,
            }
            .to_packet(),
        )?;
    }

    connection.send(
        &SetRequestFileId {
            file_hash: download.file_hash,
        }
        .to_packet(),
    )?;
    let status = wait_for_file_status(connection, download, exchange_version, on_sources)?;

    if download.chunk_count() == 1 && download.chunk_hashes.is_empty() {
        download.chunk_hashes = vec![download.file_hash];
    }
    if download.chunk_count() > 1 && download.chunk_hashes.len() != download.chunk_count() {
        request_hashset(connection, download, exchange_version, on_sources)?;
    }

    // Join the peer's upload queue. Real peers answer AcceptUploadRequest
    // once a slot is granted (or an eMule QueueRanking while waiting).
    connection.send(
        &StartUploadRequest {
            file_hash: download.file_hash,
        }
        .to_packet(),
    )?;
    wait_for_upload_slot(
        connection,
        download,
        &status,
        exchange_version,
        on_sources,
        should_stop,
        on_queued,
    )
}

/// Reuses an already negotiated peer connection for another file (A4AF),
/// sending `SetRequestFileId`/`StartUploadRequest` for `download` and waiting
/// for its upload slot. The callback may defer again to another target.
pub fn switch_peer_download_with_queue_callback(
    connection: &mut Connection,
    download: &mut Download,
    exchange_version: u32,
    should_stop: &dyn Fn() -> bool,
    on_sources: &mut dyn FnMut(Vec<Source>),
    on_queued: &mut dyn FnMut(QueuedPeerInfo) -> bool,
) -> io::Result<PrepareOutcome> {
    if should_stop() {
        return Err(cancelled());
    }
    connection.send(
        &SetRequestFileId {
            file_hash: download.file_hash,
        }
        .to_packet(),
    )?;
    let status = wait_for_file_status(connection, download, exchange_version, on_sources)?;
    if download.chunk_count() == 1 && download.chunk_hashes.is_empty() {
        download.chunk_hashes = vec![download.file_hash];
    }
    if download.chunk_count() > 1 && download.chunk_hashes.len() != download.chunk_count() {
        request_hashset(connection, download, exchange_version, on_sources)?;
    }
    connection.send(
        &StartUploadRequest {
            file_hash: download.file_hash,
        }
        .to_packet(),
    )?;
    wait_for_upload_slot(
        connection,
        download,
        &status,
        exchange_version,
        on_sources,
        should_stop,
        on_queued,
    )
}

/// Downloads one specific chunk from an already-prepared peer connection.
pub fn download_chunk_from_peer(
    connection: &mut Connection,
    download: &mut Download,
    store: &mut dyn BlockStore,
    index: usize,
    on_progress: &mut dyn FnMut(&Download),
    should_stop: &dyn Fn() -> bool,
) -> io::Result<()> {
    let mut ignore_sources = |_: Vec<Source>| {};
    download_chunk(
        connection,
        download,
        store,
        index,
        on_progress,
        should_stop,
        0,
        &mut ignore_sources,
    )
}

/// Like [`download_chunk_from_peer`], parsing interleaved eMule
/// `SourcesResult` packets using the negotiated `exchange_version`.
#[allow(clippy::too_many_arguments)]
pub fn download_chunk_from_peer_with_sources(
    connection: &mut Connection,
    download: &mut Download,
    store: &mut dyn BlockStore,
    index: usize,
    on_progress: &mut dyn FnMut(&Download),
    should_stop: &dyn Fn() -> bool,
    exchange_version: u32,
    on_sources: &mut dyn FnMut(Vec<Source>),
) -> io::Result<()> {
    download_chunk(
        connection,
        download,
        store,
        index,
        on_progress,
        should_stop,
        exchange_version,
        on_sources,
    )
}

/// Like [`download_from_peer_cancellable`], using the supplied client
/// `Hello` (real client ID, ports and server address).
pub fn download_from_peer_cancellable_with_hello(
    connection: &mut Connection,
    download: &mut Download,
    store: &mut dyn BlockStore,
    hello: ClientHello,
    mut on_chunk: impl FnMut(&Download),
    should_stop: impl Fn() -> bool,
) -> io::Result<usize> {
    let mut ignore_sources = |_: Vec<Source>| {};
    let exchange_version = prepare_peer_download_with_sources(
        connection,
        download,
        hello,
        &should_stop,
        &mut ignore_sources,
    )?;

    let mut fetched = 0;
    for index in 0..download.chunk_count() {
        if download.chunk_complete(index) {
            continue;
        }
        if should_stop() {
            return Err(cancelled());
        }
        download_chunk(
            connection,
            download,
            store,
            index,
            &mut on_chunk,
            &should_stop,
            exchange_version,
            &mut ignore_sources,
        )?;
        fetched += 1;
        on_chunk(download);
    }
    Ok(fetched)
}

fn handle_source_exchange_packet(
    packet: &Packet,
    file_hash: &[u8; 16],
    exchange_version: u32,
    on_sources: &mut dyn FnMut(Vec<Source>),
) -> io::Result<bool> {
    if packet.protocol != ProtocolType::EMule
        || packet.command != ClientCommandExt::SourcesResult as u8
    {
        return Ok(false);
    }
    let result = SourcesResult::parse(&packet.payload, exchange_version)?;
    if result.file_hash == *file_hash && !result.sources.is_empty() {
        on_sources(result.sources);
    }
    Ok(true)
}

fn wait_for_hello_answer(connection: &mut Connection) -> io::Result<HelloInfo> {
    loop {
        let packet = connection.recv()?;
        if packet.command == ClientCommand::HelloAnswer as u8 {
            return HelloInfo::parse(&packet.payload, true);
        }
        if matches!(
            ClientCommand::from_u8(packet.command),
            Some(ClientCommand::CancelTransfer)
        ) {
            return Err(io::Error::new(
                io::ErrorKind::ConnectionAborted,
                "peer cancelled handshake",
            ));
        }
    }
}

fn apply_file_description(packet: &Packet, download: &mut Download) -> bool {
    if packet.protocol != ProtocolType::EMule
        || packet.command != ClientCommandExt::FileDescription as u8
    {
        return false;
    }
    if let Ok((rating, comment)) = parse_file_description(&packet.payload) {
        if rating > 0 {
            download.rating = rating;
        }
        if !comment.is_empty() {
            download.comment = comment;
        }
    }
    true
}

fn wait_for_file_status(
    connection: &mut Connection,
    download: &mut Download,
    exchange_version: u32,
    on_sources: &mut dyn FnMut(Vec<Source>),
) -> io::Result<FileStatus> {
    loop {
        let packet = connection.recv()?;
        if apply_file_description(&packet, download) {
            continue;
        }
        if handle_source_exchange_packet(
            &packet,
            &download.file_hash,
            exchange_version,
            on_sources,
        )? {
            continue;
        }
        match ClientCommand::from_u8(packet.command) {
            Some(ClientCommand::FileState) => {
                let status = FileStatus::parse(&packet.payload, true)?;
                if status.file_hash == Some(download.file_hash) {
                    return Ok(status);
                }
            }
            Some(ClientCommand::FileRequestAnswerNoFile) => {
                return Err(no_file_error());
            }
            Some(ClientCommand::CancelTransfer) => {
                return Err(io::Error::new(
                    io::ErrorKind::ConnectionAborted,
                    "peer cancelled transfer",
                ));
            }
            Some(ClientCommand::HelloAnswer) => {}
            _ => {}
        }
    }
}

fn wait_for_upload_slot(
    connection: &mut Connection,
    download: &mut Download,
    status: &FileStatus,
    exchange_version: u32,
    on_sources: &mut dyn FnMut(Vec<Source>),
    should_stop: &dyn Fn() -> bool,
    on_queued: &mut dyn FnMut(QueuedPeerInfo) -> bool,
) -> io::Result<PrepareOutcome> {
    let mut queue_rank: Option<u16> = None;
    let mut queued_at: Option<Instant> = None;
    let has_useful_chunks = status.chunks.is_empty()
        || status.chunks.iter().enumerate().any(|(index, present)| {
            *present && index < download.chunk_count() && !download.chunk_complete(index)
        });
    loop {
        if should_stop() {
            return Err(cancelled());
        }
        let packet = match connection.recv() {
            Ok(packet) => packet,
            Err(error)
                if queue_rank.is_some()
                    && matches!(
                        error.kind(),
                        io::ErrorKind::WouldBlock
                            | io::ErrorKind::TimedOut
                            | io::ErrorKind::UnexpectedEof
                            | io::ErrorKind::ConnectionReset
                    ) =>
            {
                let rank = queue_rank.unwrap_or(0);
                let since = queued_at.unwrap_or_else(Instant::now);
                let closes = matches!(
                    error.kind(),
                    io::ErrorKind::UnexpectedEof | io::ErrorKind::ConnectionReset
                );
                if closes || since.elapsed() >= PEER_QUEUE_WAIT_MAX {
                    return Err(io::Error::new(
                        io::ErrorKind::WouldBlock,
                        format!("peer queued at position {rank}"),
                    ));
                }
                continue;
            }
            Err(error) => return Err(error),
        };
        if apply_file_description(&packet, download) {
            continue;
        }
        if handle_source_exchange_packet(
            &packet,
            &download.file_hash,
            exchange_version,
            on_sources,
        )? {
            continue;
        }
        if packet.protocol == ProtocolType::EMule
            && packet.command == ClientCommandExt::QueueRanking as u8
        {
            let rank = packet
                .payload
                .get(..2)
                .map(|bytes| u16::from_le_bytes(bytes.try_into().unwrap()))
                .unwrap_or(0);
            let info = QueuedPeerInfo {
                rank,
                has_useful_chunks,
            };
            if on_queued(info) {
                return Ok(PrepareOutcome::Queued {
                    exchange_version,
                    queued: info,
                });
            }
            // Stay connected in the peer's queue instead of disconnecting and
            // losing our place; real eMule/aMule peers send AcceptUploadRequest
            // once a slot is granted.
            if queued_at.is_none() {
                queued_at = Some(Instant::now());
            }
            queue_rank = Some(rank);
            continue;
        }
        match ClientCommand::from_u8(packet.command) {
            Some(ClientCommand::AcceptUploadRequest) => {
                AcceptUploadRequest::parse(&packet.payload)?;
                return Ok(PrepareOutcome::Ready(exchange_version));
            }
            Some(ClientCommand::FileRequestAnswerNoFile) => return Err(no_file_error()),
            Some(ClientCommand::CancelTransfer) => {
                return Err(io::Error::new(
                    io::ErrorKind::ConnectionAborted,
                    "peer cancelled transfer",
                ));
            }
            Some(ClientCommand::FileState) => {
                let status = FileStatus::parse(&packet.payload, true)?;
                if status.file_hash.is_some() && status.file_hash != Some(download.file_hash) {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "peer switched file during handshake",
                    ));
                }
            }
            Some(ClientCommand::HelloAnswer) | Some(ClientCommand::Hello) | None => {}
            _ => {}
        }
    }
}

/// Requests and verifies the hashset for a multi-chunk download.
pub fn request_hashset(
    connection: &mut Connection,
    download: &mut Download,
    exchange_version: u32,
    on_sources: &mut dyn FnMut(Vec<Source>),
) -> io::Result<()> {
    connection.send(
        &HashSetRequest {
            file_hash: download.file_hash,
        }
        .to_packet(),
    )?;

    loop {
        let packet = connection.recv()?;
        if apply_file_description(&packet, download) {
            continue;
        }
        if handle_source_exchange_packet(
            &packet,
            &download.file_hash,
            exchange_version,
            on_sources,
        )? {
            continue;
        }
        match ClientCommand::from_u8(packet.command) {
            Some(ClientCommand::FileRequestAnswerNoFile) => return Err(no_file_error()),
            Some(ClientCommand::CancelTransfer) => {
                return Err(io::Error::new(
                    io::ErrorKind::ConnectionAborted,
                    "peer cancelled transfer",
                ));
            }
            _ => {}
        }
        if packet.command != ClientCommand::HashSetAnswer as u8 {
            continue;
        }
        let response = HashSetResponse::parse(&packet.payload)?;
        if response.file_hash != download.file_hash {
            continue;
        }
        if !response.verify() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "peer sent an invalid hashset",
            ));
        }
        if response.hashes.len() != download.chunk_count() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "hashset size does not match the file",
            ));
        }
        download.chunk_hashes = response.hashes;
        return Ok(());
    }
}

fn no_file_error() -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, "peer does not have file")
}

struct CompressedBlock {
    start: u64,
    compressed_size: usize,
    data: Vec<u8>,
}

struct BlockTransfer {
    start: u64,
    end: u64,
    missing: GapList,
    compressed: Option<CompressedBlock>,
    sent_at: Instant,
    rtt_recorded: bool,
}

/// Minimum/maximum in-flight request window (aMule `STANDARD_BLOCKS_REQUEST`
/// floor and 24-block OS socket-buffer ceiling).
const MIN_PIPELINE_DEPTH: usize = 3;
const MAX_PIPELINE_DEPTH: usize = 24;
/// `RequestParts` carries at most three block ranges per packet.
const BLOCKS_PER_REQUEST: usize = 3;

/// Sizes the request window from bandwidth-delay product:
/// `2 * BDP + floor`, clamped to [3, 24] like aMule's `SendBlockRequests`.
fn adaptive_pipeline_depth(min_rtt: Option<Duration>, rate_bps: f64) -> usize {
    let rtt_secs = min_rtt
        .map(|rtt| rtt.as_secs_f64())
        .unwrap_or(0.001)
        .max(0.001);
    let bdp_blocks = rate_bps.max(0.0) * rtt_secs / BLOCK_SIZE as f64;
    let cap = 2 * (bdp_blocks as usize) + MIN_PIPELINE_DEPTH;
    cap.clamp(MIN_PIPELINE_DEPTH, MAX_PIPELINE_DEPTH)
}

fn record_rate_sample(
    window_start: &mut Instant,
    window_bytes: &mut u64,
    rate_bps: &mut f64,
    bytes: u64,
) {
    *window_bytes = window_bytes.saturating_add(bytes);
    let elapsed = window_start.elapsed();
    if elapsed >= Duration::from_millis(250) {
        let sample = *window_bytes as f64 / elapsed.as_secs_f64();
        *rate_bps = if *rate_bps <= 0.0 {
            sample
        } else {
            0.5 * *rate_bps + 0.5 * sample
        };
        *window_start = Instant::now();
        *window_bytes = 0;
    }
}

fn block_requests_packet(file_hash: [u8; 16], ranges: &[(u64, u64)]) -> Packet {
    if ranges
        .iter()
        .any(|(_, block_end)| *block_end > u32::MAX as u64)
    {
        BlockRequestI64 {
            file_hash,
            blocks: ranges.to_vec(),
        }
        .to_packet()
    } else {
        BlockRequest {
            file_hash,
            blocks: ranges
                .iter()
                .map(|(start, end)| (*start as u32, *end as u32))
                .collect(),
        }
        .to_packet()
    }
}

#[cfg(test)]
fn block_request_packet(file_hash: [u8; 16], offset: u64, block_end: u64) -> Packet {
    block_requests_packet(file_hash, &[(offset, block_end)])
}

fn resend_pending_blocks(
    connection: &mut Connection,
    file_hash: [u8; 16],
    pending: &std::collections::VecDeque<BlockTransfer>,
) -> io::Result<()> {
    let ranges: Vec<(u64, u64)> = pending
        .iter()
        .map(|block| (block.start, block.end))
        .collect();
    for chunk in ranges.chunks(BLOCKS_PER_REQUEST) {
        connection.send(&block_requests_packet(file_hash, chunk))?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn download_chunk(
    connection: &mut Connection,
    download: &mut Download,
    store: &mut dyn BlockStore,
    index: usize,
    on_progress: &mut dyn FnMut(&Download),
    should_stop: &dyn Fn() -> bool,
    exchange_version: u32,
    on_sources: &mut dyn FnMut(Vec<Source>),
) -> io::Result<()> {
    let (start, end) = download.chunk_range(index);
    let mut next_offset = start;
    let mut pending: std::collections::VecDeque<BlockTransfer> = std::collections::VecDeque::new();
    let mut min_rtt: Option<Duration> = None;
    let mut rate_bps = 0.0f64;
    let mut rate_window_start = Instant::now();
    let mut rate_window_bytes = 0u64;

    loop {
        if should_stop() {
            return Err(cancelled());
        }

        let pipeline_depth = adaptive_pipeline_depth(min_rtt, rate_bps);
        while pending.len() < pipeline_depth && next_offset < end {
            let mut ranges = Vec::new();
            let max_batch = BLOCKS_PER_REQUEST.min(pipeline_depth - pending.len());
            while ranges.len() < max_batch && next_offset < end {
                let block_end = (next_offset + BLOCK_SIZE).min(end);
                if !download.gaps.intersects(next_offset, block_end) {
                    next_offset = block_end;
                    continue;
                }
                ranges.push((next_offset, block_end));
                let mut missing = GapList::new();
                missing.add(next_offset, block_end);
                pending.push_back(BlockTransfer {
                    start: next_offset,
                    end: block_end,
                    missing,
                    compressed: None,
                    sent_at: Instant::now(),
                    rtt_recorded: false,
                });
                next_offset = block_end;
            }
            if ranges.is_empty() {
                break;
            }
            connection.send(&block_requests_packet(download.file_hash, &ranges))?;
        }

        if pending.is_empty() {
            if next_offset >= end {
                break;
            }
            continue;
        }

        let packet = connection.recv()?;

        if apply_file_description(&packet, download) {
            continue;
        }

        if handle_source_exchange_packet(
            &packet,
            &download.file_hash,
            exchange_version,
            on_sources,
        )? {
            continue;
        }

        if packet.protocol == ProtocolType::EMule
            && (packet.command == ClientCommandExt::CompressedPart as u8
                || packet.command == ClientCommandExt::CompressedPartI64 as u8)
        {
            let (part_hash, part_start, part_size, part_data) =
                if packet.command == ClientCommandExt::CompressedPartI64 as u8 {
                    let part = CompressedPartI64::parse(&packet.payload)?;
                    (part.file_hash, part.start, part.compressed_size, part.data)
                } else {
                    let part = CompressedPart::parse(&packet.payload)?;
                    (
                        part.file_hash,
                        part.start as u64,
                        part.compressed_size,
                        part.data,
                    )
                };
            if part_hash != download.file_hash {
                continue;
            }
            let Some(block_index) = pending
                .iter()
                .position(|block| part_start >= block.start && part_start < block.end)
            else {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("compressed block starts at {part_start}, not requested"),
                ));
            };
            if part_start == pending[block_index].start && !pending[block_index].rtt_recorded {
                let sample = pending[block_index].sent_at.elapsed();
                min_rtt = Some(min_rtt.map_or(sample, |current| current.min(sample)));
                pending[block_index].rtt_recorded = true;
            }
            record_rate_sample(
                &mut rate_window_start,
                &mut rate_window_bytes,
                &mut rate_bps,
                part_data.len() as u64,
            );
            let block_start = pending[block_index].start;
            let block_end = pending[block_index].end;
            let block_len = (block_end - block_start) as usize;
            let max_compressed = block_len.saturating_add(1024);
            if part_size as usize > max_compressed {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "compressed block size {} exceeds maximum {max_compressed}",
                        part_size
                    ),
                ));
            }
            let block = &mut pending[block_index];
            let compressed = block.compressed.get_or_insert_with(|| CompressedBlock {
                start: part_start,
                compressed_size: part_size as usize,
                data: Vec::with_capacity(part_size as usize),
            });
            if compressed.start != part_start || compressed.compressed_size != part_size as usize {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "inconsistent compressed block fragments",
                ));
            }
            compressed.data.extend_from_slice(&part_data);
            if compressed.data.len() > compressed.compressed_size {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "compressed block exceeded declared size",
                ));
            }
            if compressed.data.len() == compressed.compressed_size {
                let data = decompress_block(&compressed.data, block_len)?;
                store.write_at(block_start, &data)?;
                download.receive(block_start, block_end);
                pending[block_index].missing.fill(block_start, block_end);
                pending.remove(block_index);
                if !(block_start == start && block_end == end) {
                    on_progress(download);
                }
            }
            continue;
        }

        match ClientCommand::from_u8(packet.command) {
            Some(ClientCommand::AcceptUploadRequest) => {
                // Some peers grant the slot after our first part request;
                // resend pending requests so they serve the blocks.
                resend_pending_blocks(connection, download.file_hash, &pending)?;
                let _ = AcceptUploadRequest::parse(&packet.payload);
                continue;
            }
            Some(ClientCommand::CancelTransfer) => {
                return Err(io::Error::new(
                    io::ErrorKind::ConnectionAborted,
                    "peer cancelled transfer",
                ));
            }
            Some(ClientCommand::FileRequestAnswerNoFile) => return Err(no_file_error()),
            Some(ClientCommand::OutOfPartRequest) => {
                return Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    "peer has no requested part",
                ));
            }
            _ => {}
        }
        let (part_hash, part_start, part_end, part_data) = if packet.protocol == ProtocolType::EMule
            && packet.command == ClientCommandExt::SendingPartI64 as u8
        {
            let part = SendingPartI64::parse(&packet.payload)?;
            (part.file_hash, part.start, part.end, part.data)
        } else if packet.command == ClientCommand::SendingPart as u8 {
            let part = SendingPart::parse(&packet.payload)?;
            (
                part.file_hash,
                part.start as u64,
                part.end as u64,
                part.data,
            )
        } else {
            continue;
        };
        if part_hash != download.file_hash {
            continue;
        }
        let Some(block_index) = pending
            .iter()
            .position(|block| part_start >= block.start && part_end <= block.end)
        else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("uncompressed part [{part_start}, {part_end}) outside requested blocks"),
            ));
        };
        if part_start == pending[block_index].start && !pending[block_index].rtt_recorded {
            let sample = pending[block_index].sent_at.elapsed();
            min_rtt = Some(min_rtt.map_or(sample, |current| current.min(sample)));
            pending[block_index].rtt_recorded = true;
        }
        record_rate_sample(
            &mut rate_window_start,
            &mut rate_window_bytes,
            &mut rate_bps,
            part_data.len() as u64,
        );
        store.write_at(part_start, &part_data)?;
        download.receive(part_start, part_end);
        let block_end = pending[block_index].end;
        pending[block_index].missing.fill(part_start, part_end);
        let complete = pending[block_index].missing.is_empty();
        if complete {
            pending.remove(block_index);
        }
        if !(complete && part_end == end) {
            on_progress(download);
        }
        let _ = block_end;
    }

    let data = store.read_at(start, (end - start) as usize)?;
    if download.chunk_hashes.get(index).is_some() && !download.verify_chunk(index, &data) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("hash mismatch for chunk {index}"),
        ));
    }
    Ok(())
}

fn decompress_block(compressed: &[u8], expected: usize) -> io::Result<Vec<u8>> {
    let decoder = ZlibDecoder::new(compressed);
    let mut data = Vec::with_capacity(expected);
    decoder.take(expected as u64 + 1).read_to_end(&mut data)?;
    if data.len() != expected {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "compressed block decompressed to {} bytes, expected {expected}",
                data.len()
            ),
        ));
    }
    Ok(data)
}

fn cancelled() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, "transfer cancelled")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::while_let_loop)]

    use super::*;
    use crate::client::FileStatus;
    use crate::packet::Packet;
    use lphant_core::md4::md4;
    use lphant_core::partfile::PartFileStore;
    use std::net::TcpListener;
    use std::thread;
    use std::time::Duration;

    fn read_source_request(stream: &mut std::net::TcpStream, hash: [u8; 16]) {
        let request = Packet::read(stream).unwrap();
        assert_eq!(request.protocol, ProtocolType::EMule);
        assert_eq!(request.command, ClientCommandExt::SourcesRequest as u8);
        assert_eq!(request.payload, hash);
    }

    #[test]
    fn large_file_block_requests_use_i64_emule_packet() {
        let hash = [0xAB; 16];
        let below = block_request_packet(hash, 100, 200);
        assert_eq!(below.protocol, ProtocolType::EDonkey);
        assert_eq!(below.command, ClientCommand::RequestParts as u8);
        assert_eq!(below.payload.len(), 40);
        assert_eq!(
            BlockRequest::parse(&below.payload).unwrap().blocks,
            vec![(100, 200)]
        );

        let offset = u32::MAX as u64 - 10;
        let end = offset + 100;
        let above = block_request_packet(hash, offset, end);
        assert_eq!(above.protocol, ProtocolType::EMule);
        assert_eq!(above.command, ClientCommandExt::RequestPartsI64 as u8);
        assert_eq!(above.payload.len(), 64);
        assert_eq!(
            BlockRequestI64::parse(&above.payload).unwrap().blocks,
            vec![(offset, end)]
        );
    }

    #[test]
    fn source_exchange_receives_sources_during_handshake() {
        let hash = [0xAB; 16];
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let peer = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::Hello as u8
            );
            ClientHello {
                user_hash: [0x11; 16],
                user_id: 0,
                tcp_port: 4662,
                user_name: "peer".to_string(),
                udp_port: 0,
                server_ip: 0,
                server_port: 0,
                response: true,
            }
            .to_packet()
            .write(&mut stream)
            .unwrap();
            read_source_request(&mut stream, hash);
            SourcesResult {
                file_hash: hash,
                sources: vec![Source {
                    ip: u32::from_le_bytes([10, 0, 0, 9]),
                    port: 6000,
                    crypt_options: 0,
                    user_hash: Some([0x99; 16]),
                }],
            }
            .to_packet(2)
            .write(&mut stream)
            .unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::SetRequestFileID as u8
            );
            FileStatus {
                file_hash: Some(hash),
                chunks: vec![true],
            }
            .to_packet(ClientCommand::FileState as u8)
            .write(&mut stream)
            .unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::StartUploadRequest as u8
            );
            AcceptUploadRequest.to_packet().write(&mut stream).unwrap();
            thread::sleep(Duration::from_millis(50));
        });

        let mut connection = Connection::connect(address).unwrap();
        connection
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let hello = ClientHello {
            user_hash: [0x22; 16],
            user_id: 0,
            tcp_port: 4662,
            user_name: "client".to_string(),
            udp_port: 0,
            server_ip: 0,
            server_port: 0,
            response: false,
        };
        let mut download = Download::new(hash, 10, vec![hash]);
        let mut received = Vec::new();
        let mut on_sources = |sources: Vec<Source>| received.extend(sources);
        let version = prepare_peer_download_with_sources(
            &mut connection,
            &mut download,
            hello,
            &|| false,
            &mut on_sources,
        )
        .unwrap();
        assert_eq!(version, 2);
        assert_eq!(
            received,
            vec![Source {
                ip: u32::from_le_bytes([10, 0, 0, 9]),
                port: 6000,
                crypt_options: 0,
                user_hash: Some([0x99; 16]),
            }]
        );
        peer.join().unwrap();
    }

    #[test]
    fn upload_queue_ranking_waits_for_slot_instead_of_failing() {
        let hash = [0xAB; 16];
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let peer = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::Hello as u8
            );
            ClientHello {
                user_hash: [0x11; 16],
                user_id: 0,
                tcp_port: 4662,
                user_name: "peer".to_string(),
                udp_port: 0,
                server_ip: 0,
                server_port: 0,
                response: true,
            }
            .to_packet()
            .write(&mut stream)
            .unwrap();
            read_source_request(&mut stream, hash);
            SourcesResult {
                file_hash: hash,
                sources: Vec::new(),
            }
            .to_packet(2)
            .write(&mut stream)
            .unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::SetRequestFileID as u8
            );
            FileStatus {
                file_hash: Some(hash),
                chunks: vec![true],
            }
            .to_packet(ClientCommand::FileState as u8)
            .write(&mut stream)
            .unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::StartUploadRequest as u8
            );
            Packet::with_protocol(
                ClientCommandExt::QueueRanking as u8,
                ProtocolType::EMule,
                42u16.to_le_bytes().to_vec(),
            )
            .write(&mut stream)
            .unwrap();
            thread::sleep(Duration::from_millis(80));
            AcceptUploadRequest.to_packet().write(&mut stream).unwrap();
            thread::sleep(Duration::from_millis(50));
        });

        let mut connection = Connection::connect(address).unwrap();
        connection
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let hello = ClientHello {
            user_hash: [0x22; 16],
            user_id: 0,
            tcp_port: 4662,
            user_name: "client".to_string(),
            udp_port: 0,
            server_ip: 0,
            server_port: 0,
            response: false,
        };
        let mut download = Download::new(hash, 10, vec![hash]);
        let mut received = Vec::new();
        let mut on_sources = |sources: Vec<Source>| received.extend(sources);
        let version = prepare_peer_download_with_sources(
            &mut connection,
            &mut download,
            hello,
            &|| false,
            &mut on_sources,
        )
        .unwrap();
        assert_eq!(version, 2);
        assert!(received.is_empty());
        peer.join().unwrap();
    }

    #[test]
    fn downloads_one_chunk_from_mock_peer() {
        let data: Vec<u8> = (0..20_000).map(|i| (i * 31 + 7) as u8).collect();
        let chunk_hash = md4(&data);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();

        let peer_data = data.clone();
        let peer = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();

            let hello = Packet::read(&mut stream).unwrap();
            assert_eq!(hello.command, ClientCommand::Hello as u8);
            ClientHello {
                user_hash: [0x11; 16],
                user_id: 0,
                tcp_port: 4662,
                user_name: "peer".to_string(),
                udp_port: 0,
                server_ip: 0,
                server_port: 0,
                response: true,
            }
            .to_packet()
            .write(&mut stream)
            .unwrap();
            read_source_request(&mut stream, chunk_hash);
            let request = Packet::read(&mut stream).unwrap();
            assert_eq!(request.command, ClientCommand::SetRequestFileID as u8);
            FileStatus {
                file_hash: Some(chunk_hash),
                chunks: vec![true],
            }
            .to_packet(ClientCommand::FileState as u8)
            .write(&mut stream)
            .unwrap();
            let start = Packet::read(&mut stream).unwrap();
            assert_eq!(start.command, ClientCommand::StartUploadRequest as u8);
            AcceptUploadRequest.to_packet().write(&mut stream).unwrap();

            loop {
                let request = match Packet::read(&mut stream) {
                    Ok(packet) => packet,
                    Err(_) => break,
                };
                if request.command != ClientCommand::RequestParts as u8 {
                    continue;
                }
                let request = BlockRequest::parse(&request.payload).unwrap();
                for (start, end) in request.blocks {
                    let mut cursor = start;
                    while cursor < end {
                        let next = (cursor + 10_000).min(end);
                        SendingPart {
                            file_hash: chunk_hash,
                            start: cursor,
                            end: next,
                            data: peer_data[cursor as usize..next as usize].to_vec(),
                        }
                        .to_packet()
                        .write(&mut stream)
                        .unwrap();
                        cursor = next;
                    }
                }
            }
        });

        let mut connection = Connection::connect(address).unwrap();
        connection
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();

        let path = std::env::temp_dir().join(format!(
            "lphant-download-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut store = PartFileStore::open(&path).unwrap();
        let mut download = Download::new(chunk_hash, data.len() as u64, vec![chunk_hash]);

        let fetched = download_from_peer(&mut connection, &mut download, &mut store).unwrap();
        assert_eq!(fetched, 1);
        assert!(download.is_complete());
        assert_eq!(store.read_at(0, data.len()).unwrap(), data);

        std::fs::remove_file(&path).ok();
        drop(connection);
        peer.join().unwrap();
    }

    #[test]
    fn downloads_two_chunks_with_remote_hashset() {
        use lphant_core::ed2k::PART_SIZE;

        let size = PART_SIZE as usize + 1000;
        let data: Vec<u8> = (0..size).map(|i| (i * 17 + 5) as u8).collect();
        let chunk1 = md4(&data[..PART_SIZE as usize]);
        let chunk2 = md4(&data[PART_SIZE as usize..]);
        let mut joined = Vec::new();
        joined.extend_from_slice(&chunk1);
        joined.extend_from_slice(&chunk2);
        let file_hash = md4(&joined);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let peer_data = data.clone();

        let peer = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();

            let hello = Packet::read(&mut stream).unwrap();
            assert_eq!(hello.command, ClientCommand::Hello as u8);
            ClientHello {
                user_hash: [0x22; 16],
                user_id: 0,
                tcp_port: 4662,
                user_name: "peer".to_string(),
                udp_port: 0,
                server_ip: 0,
                server_port: 0,
                response: true,
            }
            .to_packet()
            .write(&mut stream)
            .unwrap();
            read_source_request(&mut stream, file_hash);
            let request = Packet::read(&mut stream).unwrap();
            assert_eq!(request.command, ClientCommand::SetRequestFileID as u8);
            FileStatus {
                file_hash: Some(file_hash),
                chunks: vec![true, true],
            }
            .to_packet(ClientCommand::FileState as u8)
            .write(&mut stream)
            .unwrap();
            let request = Packet::read(&mut stream).unwrap();
            assert_eq!(request.command, ClientCommand::HashSetRequest as u8);
            let mut payload = file_hash.to_vec();
            payload.extend_from_slice(&2u16.to_le_bytes());
            payload.extend_from_slice(&chunk1);
            payload.extend_from_slice(&chunk2);
            Packet::new(ClientCommand::HashSetAnswer as u8, payload)
                .write(&mut stream)
                .unwrap();
            let start = Packet::read(&mut stream).unwrap();
            assert_eq!(start.command, ClientCommand::StartUploadRequest as u8);
            AcceptUploadRequest.to_packet().write(&mut stream).unwrap();

            loop {
                let request = match Packet::read(&mut stream) {
                    Ok(packet) => packet,
                    Err(_) => break,
                };
                if request.command != ClientCommand::RequestParts as u8 {
                    continue;
                }
                let request = BlockRequest::parse(&request.payload).unwrap();
                for (start, end) in request.blocks {
                    let mut cursor = start;
                    while cursor < end {
                        let next = (cursor + 10_000).min(end);
                        SendingPart {
                            file_hash,
                            start: cursor,
                            end: next,
                            data: peer_data[cursor as usize..next as usize].to_vec(),
                        }
                        .to_packet()
                        .write(&mut stream)
                        .unwrap();
                        cursor = next;
                    }
                }
            }
        });

        let mut connection = Connection::connect(address).unwrap();
        connection
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();

        let path = std::env::temp_dir().join(format!(
            "lphant-multichunk-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut store = PartFileStore::open(&path).unwrap();
        let mut download = Download::new(file_hash, size as u64, Vec::new());

        let fetched = download_from_peer(&mut connection, &mut download, &mut store).unwrap();
        assert_eq!(fetched, 2);
        assert!(download.is_complete());
        assert_eq!(download.chunk_hashes, vec![chunk1, chunk2]);
        assert_eq!(store.len(), size as u64);
        assert_eq!(store.read_at(0, 100).unwrap(), data[..100].to_vec());
        assert_eq!(
            store.read_at(PART_SIZE - 50, 100).unwrap(),
            data[(PART_SIZE as usize) - 50..(PART_SIZE as usize) + 50].to_vec()
        );

        std::fs::remove_file(&path).ok();
        drop(connection);
        peer.join().unwrap();
    }

    #[test]
    fn downloads_one_chunk_from_compressed_parts() {
        use flate2::write::ZlibEncoder;
        use flate2::Compression;
        use std::io::Write;

        let data: Vec<u8> = (0..20_000).map(|i| (i * 13 + 5) as u8).collect();
        let data_len = data.len() as u32;
        let chunk_hash = md4(&data);
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&data).unwrap();
        let compressed = encoder.finish().unwrap();
        let split = compressed.len() / 2;
        let first = compressed[..split].to_vec();
        let second = compressed[split..].to_vec();

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let peer = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::Hello as u8
            );
            ClientHello {
                user_hash: [0x33; 16],
                user_id: 0,
                tcp_port: 4662,
                user_name: "peer".to_string(),
                udp_port: 0,
                server_ip: 0,
                server_port: 0,
                response: true,
            }
            .to_packet()
            .write(&mut stream)
            .unwrap();
            read_source_request(&mut stream, chunk_hash);
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::SetRequestFileID as u8
            );
            FileStatus {
                file_hash: Some(chunk_hash),
                chunks: vec![true],
            }
            .to_packet(ClientCommand::FileState as u8)
            .write(&mut stream)
            .unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::StartUploadRequest as u8
            );
            AcceptUploadRequest.to_packet().write(&mut stream).unwrap();
            let request = Packet::read(&mut stream).unwrap();
            assert_eq!(request.command, ClientCommand::RequestParts as u8);
            let request = BlockRequest::parse(&request.payload).unwrap();
            assert_eq!(request.blocks, vec![(0, data_len)]);
            let total = (first.len() + second.len()) as u32;
            for part in [first, second] {
                CompressedPart {
                    file_hash: chunk_hash,
                    start: 0,
                    compressed_size: total,
                    data: part,
                }
                .to_packet()
                .write(&mut stream)
                .unwrap();
            }
        });

        let mut connection = Connection::connect(address).unwrap();
        connection
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let path = std::env::temp_dir().join(format!(
            "lphant-compressed-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut store = PartFileStore::open(&path).unwrap();
        let mut download = Download::new(chunk_hash, data.len() as u64, vec![chunk_hash]);
        let fetched = download_from_peer(&mut connection, &mut download, &mut store).unwrap();
        assert_eq!(fetched, 1);
        assert!(download.is_complete());
        assert_eq!(store.read_at(0, data.len()).unwrap(), data);
        std::fs::remove_file(&path).ok();
        drop(connection);
        peer.join().unwrap();
    }

    #[test]
    fn rejects_oversized_compressed_block() {
        let data: Vec<u8> = (0..1000).map(|i| (i * 7 + 3) as u8).collect();
        let chunk_hash = md4(&data);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let peer = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::Hello as u8
            );
            ClientHello {
                user_hash: [0x44; 16],
                user_id: 0,
                tcp_port: 4662,
                user_name: "peer".to_string(),
                udp_port: 0,
                server_ip: 0,
                server_port: 0,
                response: true,
            }
            .to_packet()
            .write(&mut stream)
            .unwrap();
            read_source_request(&mut stream, chunk_hash);
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::SetRequestFileID as u8
            );
            FileStatus {
                file_hash: Some(chunk_hash),
                chunks: vec![true],
            }
            .to_packet(ClientCommand::FileState as u8)
            .write(&mut stream)
            .unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::StartUploadRequest as u8
            );
            AcceptUploadRequest.to_packet().write(&mut stream).unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::RequestParts as u8
            );
            CompressedPart {
                file_hash: chunk_hash,
                start: 0,
                compressed_size: u32::MAX,
                data: vec![0x78],
            }
            .to_packet()
            .write(&mut stream)
            .unwrap();
        });

        let mut connection = Connection::connect(address).unwrap();
        connection
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let path = std::env::temp_dir().join(format!(
            "lphant-compressed-oversize-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut store = PartFileStore::open(&path).unwrap();
        let mut download = Download::new(chunk_hash, data.len() as u64, vec![chunk_hash]);
        let error = download_from_peer(&mut connection, &mut download, &mut store).unwrap_err();
        assert!(error.to_string().contains("exceeds maximum"), "{error}");
        let _ = std::fs::remove_file(path);
        drop(connection);
        peer.join().unwrap();
    }

    #[test]
    fn adaptive_pipeline_depth_scales_with_bdp_and_clamps() {
        assert_eq!(adaptive_pipeline_depth(None, 0.0), MIN_PIPELINE_DEPTH);
        assert_eq!(
            adaptive_pipeline_depth(Some(Duration::from_millis(10)), 10.0 * 1024.0 * 1024.0),
            MIN_PIPELINE_DEPTH
        );
        assert_eq!(
            adaptive_pipeline_depth(Some(Duration::from_millis(100)), 2_000_000.0),
            5
        );
        assert_eq!(
            adaptive_pipeline_depth(Some(Duration::from_secs(1)), 100_000_000.0),
            MAX_PIPELINE_DEPTH
        );
    }

    #[test]
    fn cancellation_stops_before_fetching_blocks() {
        let data = b"cancelled transfer".to_vec();
        let hash = md4(&data);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let peer = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            thread::sleep(Duration::from_millis(200));
            drop(stream);
        });

        let mut connection = Connection::connect(address).unwrap();
        let path = std::env::temp_dir().join(format!(
            "lphant-cancel-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut store = PartFileStore::open(&path).unwrap();
        let mut download = Download::new(hash, data.len() as u64, vec![hash]);
        let error = download_from_peer_cancellable(
            &mut connection,
            &mut download,
            &mut store,
            |_| {},
            || true,
        )
        .unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::Interrupted);
        assert!(!download.is_complete());
        drop(connection);
        peer.join().unwrap();
        let _ = std::fs::remove_file(path);
    }
    #[test]
    fn receives_peer_file_description_into_download() {
        let mut download = Download::new([0x31; 16], 100, vec![[0x32; 16]]);
        let packet = crate::client::file_description_packet(5, "excelente");
        assert!(apply_file_description(&packet, &mut download));
        assert_eq!(download.rating, 5);
        assert_eq!(download.comment, "excelente");
    }
    #[test]
    fn queued_peer_can_switch_to_another_file() {
        let hash_a = [0xA1; 16];
        let hash_b = [0xB2; 16];
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let peer = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::Hello as u8
            );
            ClientHello {
                user_hash: [0x11; 16],
                user_id: 0,
                tcp_port: 4662,
                user_name: "peer".to_string(),
                udp_port: 0,
                server_ip: 0,
                server_port: 0,
                response: true,
            }
            .to_packet()
            .write(&mut stream)
            .unwrap();
            read_source_request(&mut stream, hash_a);
            SourcesResult {
                file_hash: hash_a,
                sources: Vec::new(),
            }
            .to_packet(2)
            .write(&mut stream)
            .unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::SetRequestFileID as u8
            );
            FileStatus {
                file_hash: Some(hash_a),
                chunks: vec![true],
            }
            .to_packet(ClientCommand::FileState as u8)
            .write(&mut stream)
            .unwrap();
            assert_eq!(
                Packet::read(&mut stream).unwrap().command,
                ClientCommand::StartUploadRequest as u8
            );
            Packet::with_protocol(
                ClientCommandExt::QueueRanking as u8,
                ProtocolType::EMule,
                7u16.to_le_bytes().to_vec(),
            )
            .write(&mut stream)
            .unwrap();

            let set_b = Packet::read(&mut stream).unwrap();
            assert_eq!(set_b.command, ClientCommand::SetRequestFileID as u8);
            assert_eq!(set_b.payload, hash_b);
            FileStatus {
                file_hash: Some(hash_b),
                chunks: vec![true],
            }
            .to_packet(ClientCommand::FileState as u8)
            .write(&mut stream)
            .unwrap();
            let start_b = Packet::read(&mut stream).unwrap();
            assert_eq!(start_b.command, ClientCommand::StartUploadRequest as u8);
            assert_eq!(start_b.payload, hash_b);
            AcceptUploadRequest.to_packet().write(&mut stream).unwrap();
            thread::sleep(Duration::from_millis(50));
        });

        let mut connection = Connection::connect(address).unwrap();
        connection
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let hello = ClientHello {
            user_hash: [0x22; 16],
            user_id: 0,
            tcp_port: 4662,
            user_name: "client".to_string(),
            udp_port: 0,
            server_ip: 0,
            server_port: 0,
            response: false,
        };
        let mut download_a = Download::new(hash_a, 10, vec![hash_a]);
        let mut received = Vec::new();
        let mut on_sources = |sources: Vec<Source>| received.extend(sources);
        let mut on_queued = |info: QueuedPeerInfo| {
            assert_eq!(info.rank, 7);
            true
        };
        let outcome = prepare_peer_download_with_queue_callback(
            &mut connection,
            &mut download_a,
            hello,
            &|| false,
            &mut on_sources,
            &mut on_queued,
        )
        .unwrap();
        let exchange_version = match outcome {
            PrepareOutcome::Queued {
                exchange_version,
                queued,
            } => {
                assert_eq!(queued.rank, 7);
                assert!(queued.has_useful_chunks);
                exchange_version
            }
            other => panic!("expected queued outcome, got {other:?}"),
        };

        let mut download_b = Download::new(hash_b, 20, vec![hash_b]);
        let mut never_defer = |_: QueuedPeerInfo| false;
        let switched = switch_peer_download_with_queue_callback(
            &mut connection,
            &mut download_b,
            exchange_version,
            &|| false,
            &mut on_sources,
            &mut never_defer,
        )
        .unwrap();
        assert!(matches!(switched, PrepareOutcome::Ready(_)));
        peer.join().unwrap();
    }
}
