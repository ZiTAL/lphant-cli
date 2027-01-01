//! Sequential block uploader for a single peer.
//!
//! Mirror of [`crate::downloader`]: where the downloader drives a
//! `RequestParts` exchange to fill a `.part` store, the uploader serves one
//! `RequestParts` (0x47) from an in-memory file image as `SendingPart`
//! (0x46) packets and records every byte sent both in the uploading peer's
//! slot ([`UploadQueue::record_granted`]) and in the global
//! [`CreditLedger`](crate::upload::CreditLedger).

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::sync::Mutex;

use crate::client::{
    AcceptUploadRequest, BlockRequest, CancelTransfer, SendingPart, StartUploadRequest,
};
use crate::connection::Connection;
use crate::open_files::SharedOpenFile;
use crate::packet::Packet;
use crate::protocol::{ClientCommand, ClientCommandExt, ProtocolType, BLOCK_SIZE};
use crate::upload::{CreditLedger, UploadBlock, UploadQueue};

/// Serves a single block request from `data` to the peer identified by
/// `user_hash`.
///
/// The peer must already hold an active upload slot in `queue` (see
/// [`UploadQueue::grant_next`]); this keeps slot policy with the caller and
/// makes the transport step fail before touching the wire for unknown peers.
///
/// Wire flow:
/// 1. Optionally consume a `StartUploadRequest` (0x54) for `file_hash` and
///    answer `AcceptUploadRequest` (0x55). A `CancelTransfer` (0x56) at
///    this point aborts the exchange with zero bytes sent.
/// 2. Consume one `RequestParts` (0x47). Every requested range is validated
///    against `data` before anything is sent.
/// 3. Send the ranges back as `SendingPart` (0x46) packets, split at
///    [`BLOCK_SIZE`], recording each successfully sent block in the queue
///    slot and in `ledger`.
///
/// Returns the total number of payload bytes sent. Completing/removing the
/// slot once the peer has what it asked for stays with the caller
/// ([`UploadQueue::complete`]).
fn validate_upload_blocks(file_size: u64, blocks: &[(u64, u64)]) -> io::Result<()> {
    for &(start, end) in blocks {
        if end < start || end > file_size {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("requested block [{start}, {end}) outside {file_size} bytes"),
            ));
        }
    }
    Ok(())
}

fn send_upload_block_from_reader(
    connection: &mut Connection,
    block: UploadBlock,
    scratch: &mut Vec<u8>,
    mut read: impl FnMut(&mut [u8]) -> io::Result<()>,
) -> io::Result<u64> {
    if block.end < block.start {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "requested block [{}, {}) ends before it starts",
                block.start, block.end
            ),
        ));
    }
    let len = block.end - block.start;
    if len > BLOCK_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("upload block of {len} bytes exceeds BLOCK_SIZE"),
        ));
    }
    if len == 0 {
        return Ok(0);
    }
    // Reuse the per-connection scratch buffer for the sequential read, then
    // build the packet payload directly (one allocation instead of two per
    // block).
    let len = len as usize;
    scratch.resize(len, 0);
    read(&mut scratch[..len])?;
    let i64_part = block.end > u32::MAX as u64;
    let header_len = if i64_part { 32 } else { 24 };
    let mut payload = Vec::with_capacity(header_len + len);
    payload.extend_from_slice(&block.file_hash);
    if i64_part {
        payload.extend_from_slice(&block.start.to_le_bytes());
        payload.extend_from_slice(&block.end.to_le_bytes());
    } else {
        payload.extend_from_slice(&(block.start as u32).to_le_bytes());
        payload.extend_from_slice(&(block.end as u32).to_le_bytes());
    }
    payload.extend_from_slice(&scratch[..len]);
    let packet = if i64_part {
        Packet::with_protocol(
            ClientCommandExt::SendingPartI64 as u8,
            ProtocolType::EMule,
            payload,
        )
    } else {
        Packet::new(ClientCommand::SendingPart as u8, payload)
    };
    connection.send(&packet)?;
    Ok(len as u64)
}

fn send_upload_block(
    connection: &mut Connection,
    file: &mut File,
    block: UploadBlock,
    scratch: &mut Vec<u8>,
) -> io::Result<u64> {
    let start = block.start;
    send_upload_block_from_reader(connection, block, scratch, |buffer| {
        file.seek(SeekFrom::Start(start))?;
        file.read_exact(buffer)
    })
}

fn upload_file_blocks(
    connection: &mut Connection,
    file: &mut File,
    file_hash: [u8; 16],
    blocks: &[(u64, u64)],
    mut on_sent: impl FnMut(u64),
) -> io::Result<u64> {
    let mut sent = 0u64;
    let mut scratch = Vec::with_capacity(BLOCK_SIZE as usize);
    for &(start, end) in blocks {
        let mut cursor = start;
        while cursor < end {
            let next = if end - cursor > BLOCK_SIZE {
                cursor + BLOCK_SIZE
            } else {
                end
            };
            let bytes = send_upload_block(
                connection,
                file,
                UploadBlock {
                    file_hash,
                    start: cursor,
                    end: next,
                },
                &mut scratch,
            )?;
            if bytes > 0 {
                on_sent(bytes);
                sent += bytes;
            }
            cursor = next;
        }
    }
    Ok(sent)
}

/// Serves already-parsed block ranges from `file` (on disk) to the peer.
///
/// Same slot/credit policy as [`upload_to_peer`], but reads each block from
/// disk instead of an in-memory image, so shared files are not loaded whole.
#[allow(clippy::too_many_arguments)]
pub fn upload_file_to_peer(
    connection: &mut Connection,
    queue: &mut UploadQueue,
    ledger: &mut CreditLedger,
    user_hash: &[u8; 16],
    file_hash: [u8; 16],
    file: &mut File,
    file_size: u64,
    blocks: &[(u64, u64)],
) -> io::Result<u64> {
    if !queue.is_active(user_hash) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "peer has no active upload slot",
        ));
    }
    validate_upload_blocks(file_size, blocks)?;
    upload_file_blocks(connection, file, file_hash, blocks, |bytes| {
        queue.record_granted(user_hash, bytes);
        ledger.record_upload(bytes);
    })
}

/// Like [`upload_file_to_peer`], but records grants/credits under short-lived
/// locks instead of holding the shared upload queue and credit ledger during
/// disk I/O and network sends (aMule-style pipelining without global stalls).
#[allow(clippy::too_many_arguments)]
pub fn upload_file_to_peer_shared(
    connection: &mut Connection,
    queue: &Mutex<UploadQueue>,
    ledger: &Mutex<CreditLedger>,
    user_hash: &[u8; 16],
    file_hash: [u8; 16],
    file: &mut File,
    file_size: u64,
    blocks: &[(u64, u64)],
) -> io::Result<u64> {
    {
        let queue = queue
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !queue.is_active(user_hash) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "peer has no active upload slot",
            ));
        }
    }
    validate_upload_blocks(file_size, blocks)?;
    upload_file_blocks(connection, file, file_hash, blocks, |bytes| {
        queue
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .record_granted(user_hash, bytes);
        ledger
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .record_upload(bytes);
    })
}

/// Sends one already-split upload block from `file`, recording its grant and
/// credit under short-lived locks after the send succeeds.
pub fn upload_block_to_peer_shared(
    connection: &mut Connection,
    queue: &Mutex<UploadQueue>,
    ledger: &Mutex<CreditLedger>,
    user_hash: &[u8; 16],
    file: &mut File,
    block: UploadBlock,
) -> io::Result<u64> {
    let mut scratch = Vec::new();
    upload_block_to_peer_with(
        connection,
        queue,
        ledger,
        user_hash,
        block,
        &mut scratch,
        |buffer| {
            file.seek(SeekFrom::Start(block.start))?;
            file.read_exact(buffer)
        },
    )
}

/// Like [`upload_block_to_peer_shared`], but reads through a cached shared
/// file handle with positional reads (`pread`/`read_at`) and reuses the
/// caller's scratch buffer across blocks. No `File::open` or seek happens
/// per block, and concurrent upload threads can share the same descriptor.
pub fn upload_block_to_peer_cached(
    connection: &mut Connection,
    queue: &Mutex<UploadQueue>,
    ledger: &Mutex<CreditLedger>,
    user_hash: &[u8; 16],
    shared: &SharedOpenFile,
    block: UploadBlock,
    scratch: &mut Vec<u8>,
) -> io::Result<u64> {
    upload_block_to_peer_with(
        connection,
        queue,
        ledger,
        user_hash,
        block,
        scratch,
        |buffer| shared.read_exact_at(block.start, buffer),
    )
}

fn upload_block_to_peer_with(
    connection: &mut Connection,
    queue: &Mutex<UploadQueue>,
    ledger: &Mutex<CreditLedger>,
    user_hash: &[u8; 16],
    block: UploadBlock,
    scratch: &mut Vec<u8>,
    read: impl FnMut(&mut [u8]) -> io::Result<()>,
) -> io::Result<u64> {
    {
        let queue = queue
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !queue.is_active(user_hash) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "peer has no active upload slot",
            ));
        }
    }
    let bytes = send_upload_block_from_reader(connection, block, scratch, read)?;
    if bytes > 0 {
        queue
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .record_granted(user_hash, bytes);
        ledger
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .record_upload(bytes);
    }
    Ok(bytes)
}

pub fn upload_to_peer(
    connection: &mut Connection,
    queue: &mut UploadQueue,
    ledger: &mut CreditLedger,
    user_hash: &[u8; 16],
    file_hash: [u8; 16],
    data: &[u8],
) -> io::Result<u64> {
    if !queue.is_active(user_hash) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "peer has no active upload slot",
        ));
    }

    let request = loop {
        let packet = connection.recv()?;
        if packet.command == ClientCommand::StartUploadRequest as u8 {
            let start = StartUploadRequest::parse(&packet.payload)?;
            if start.file_hash != file_hash {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "StartUploadRequest for a different file",
                ));
            }
            connection.send(&AcceptUploadRequest.to_packet())?;
        } else if packet.command == ClientCommand::CancelTransfer as u8 {
            CancelTransfer::parse(&packet.payload)?;
            return Ok(0);
        } else if packet.command == ClientCommand::RequestParts as u8 {
            break BlockRequest::parse(&packet.payload)?;
        }
        // Any other packet is ignored while waiting for the request.
    };

    if request.file_hash != file_hash {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "RequestParts for a different file",
        ));
    }
    // Validate every range up front so a bad block cannot leave a partial
    // transfer (and partial credits) behind.
    for &(start, end) in &request.blocks {
        if end < start || end as usize > data.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "requested block [{start}, {end}) outside {} bytes of data",
                    data.len()
                ),
            ));
        }
    }

    let mut sent = 0u64;
    for (start, end) in request.blocks {
        let mut cursor = start;
        while cursor < end {
            let next = (cursor as u64 + BLOCK_SIZE).min(end as u64) as u32;
            let part = SendingPart {
                file_hash,
                start: cursor,
                end: next,
                data: data[cursor as usize..next as usize].to_vec(),
            };
            connection.send(&part.to_packet())?;
            let bytes = (next - cursor) as u64;
            queue.record_granted(user_hash, bytes);
            ledger.record_upload(bytes);
            sent += bytes;
            cursor = next;
        }
    }
    Ok(sent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::SendingPartI64;
    use crate::packet::Packet;
    use crate::upload::UploadPeer;
    use std::net::TcpListener;
    use std::thread;
    use std::time::Duration;

    fn granted_queue(user_hash: [u8; 16], requested: u64) -> UploadQueue {
        let mut queue = UploadQueue::new(2);
        queue.enqueue(UploadPeer::new(user_hash, "peer-1", requested));
        queue.grant_next().unwrap();
        queue
    }

    #[test]
    fn uploads_blocks_to_mock_peer_and_records_credits() {
        let file_hash = [0x42; 16];
        let user_hash = [1; 16];
        // Larger than one BLOCK_SIZE so the block is split into two parts.
        let data: Vec<u8> = (0..250_000u32).map(|i| (i * 31 + 7) as u8).collect();
        let requested_end = 200_000u32;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let peer_data = data.clone();

        let peer = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();

            StartUploadRequest { file_hash }
                .to_packet()
                .write(&mut stream)
                .unwrap();
            let accept = Packet::read(&mut stream).unwrap();
            assert_eq!(accept.command, ClientCommand::AcceptUploadRequest as u8);

            BlockRequest {
                file_hash,
                blocks: vec![(0, requested_end)],
            }
            .to_packet()
            .write(&mut stream)
            .unwrap();

            let mut received = Vec::new();
            let mut parts = 0;
            while (received.len() as u32) < requested_end {
                let packet = Packet::read(&mut stream).unwrap();
                assert_eq!(packet.command, ClientCommand::SendingPart as u8);
                let part = SendingPart::parse(&packet.payload).unwrap();
                assert_eq!(part.file_hash, file_hash);
                assert_eq!(part.data.len() as u32, part.end - part.start);
                parts += 1;
                received.extend_from_slice(&part.data);
            }
            assert_eq!(parts, 2); // BLOCK_SIZE + remainder
            assert_eq!(received.as_slice(), &peer_data[..requested_end as usize]);
        });

        let mut connection = Connection::connect(address).unwrap();
        connection
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();

        let mut queue = granted_queue(user_hash, requested_end as u64);
        let mut ledger = CreditLedger::default();
        ledger.record_download(50_000);

        let sent = upload_to_peer(
            &mut connection,
            &mut queue,
            &mut ledger,
            &user_hash,
            file_hash,
            &data,
        )
        .unwrap();

        assert_eq!(sent, requested_end as u64);
        assert_eq!(queue.active().len(), 1);
        assert_eq!(queue.active()[0].granted, requested_end as u64);
        assert_eq!(ledger.uploaded, requested_end as u64);
        assert_eq!(ledger.downloaded, 50_000);
        assert_eq!(ledger.balance(), 150_000);
        assert_eq!(ledger.ratio(), 4.0);

        drop(connection);
        peer.join().unwrap();
    }

    #[test]
    fn rejects_peer_without_active_slot_before_any_io() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let peer = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            // The uploader must fail before sending anything; just observe EOF.
            let mut buffer = [0u8; 1];
            use std::io::Read as _;
            let _ = stream.read(&mut buffer);
        });

        let mut connection = Connection::connect(address).unwrap();
        let queue = UploadQueue::new(2);
        let mut queue = queue;
        let mut ledger = CreditLedger::default();

        let result = upload_to_peer(
            &mut connection,
            &mut queue,
            &mut ledger,
            &[9; 16],
            [0x42; 16],
            b"data",
        );

        assert!(result.is_err());
        assert_eq!(ledger.uploaded, 0);
        drop(connection);
        peer.join().unwrap();
    }

    #[test]
    fn rejects_block_outside_data_without_sending_or_crediting() {
        let file_hash = [0x43; 16];
        let user_hash = [2; 16];
        let data = vec![0xABu8; 1_000];

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();

        let peer = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();

            BlockRequest {
                file_hash,
                blocks: vec![(0, 2_000)],
            }
            .to_packet()
            .write(&mut stream)
            .unwrap();

            // Nothing may be sent back for an out-of-range block.
            assert!(Packet::read(&mut stream).is_err());
        });

        let mut connection = Connection::connect(address).unwrap();
        connection
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();

        let mut queue = granted_queue(user_hash, 2_000);
        let mut ledger = CreditLedger::default();

        let result = upload_to_peer(
            &mut connection,
            &mut queue,
            &mut ledger,
            &user_hash,
            file_hash,
            &data,
        );

        assert!(result.is_err());
        assert_eq!(ledger.uploaded, 0);
        assert_eq!(queue.active()[0].granted, 0);

        drop(connection);
        peer.join().unwrap();
    }

    #[test]
    fn uploads_requested_blocks_from_a_file() {
        let file_hash = [0x51; 16];
        let user_hash = [2; 16];
        let data: Vec<u8> = (0..250_000u32).map(|i| (i * 13 + 3) as u8).collect();
        let path = std::env::temp_dir().join(format!(
            "lphant-upload-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(&path, &data).unwrap();

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let expected = data[50_000..200_000].to_vec();
        let peer = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut received = Vec::new();
            while received.len() < expected.len() {
                let packet = Packet::read(&mut stream).unwrap();
                if packet.command != ClientCommand::SendingPart as u8 {
                    continue;
                }
                let part = SendingPart::parse(&packet.payload).unwrap();
                assert_eq!(part.file_hash, file_hash);
                assert_eq!(part.start as usize, 50_000 + received.len());
                received.extend_from_slice(&part.data);
            }
            assert_eq!(received, expected);
        });

        let mut connection = Connection::connect(address).unwrap();
        let mut queue = granted_queue(user_hash, 150_000);
        let mut ledger = CreditLedger::default();
        let mut file = File::open(&path).unwrap();
        let sent = upload_file_to_peer(
            &mut connection,
            &mut queue,
            &mut ledger,
            &user_hash,
            file_hash,
            &mut file,
            data.len() as u64,
            &[(50_000, 200_000)],
        )
        .unwrap();

        assert_eq!(sent, 150_000);
        assert_eq!(ledger.uploaded, 150_000);
        assert_eq!(queue.active()[0].granted, 150_000);
        peer.join().unwrap();
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn shared_file_upload_records_grants_and_credits_per_block() {
        let file_hash = [0x61; 16];
        let user_hash = [4; 16];
        let data: Vec<u8> = (0..120_000u32).map(|i| (i * 7 + 1) as u8).collect();
        let path = std::env::temp_dir().join(format!(
            "lphant-upload-shared-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::write(&path, &data).unwrap();

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let expected = data[10_000..70_000].to_vec();
        let peer = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut received = Vec::new();
            while received.len() < expected.len() {
                let packet = Packet::read(&mut stream).unwrap();
                if packet.command != ClientCommand::SendingPart as u8 {
                    continue;
                }
                let part = SendingPart::parse(&packet.payload).unwrap();
                assert_eq!(part.file_hash, file_hash);
                assert_eq!(part.start as usize, 10_000 + received.len());
                received.extend_from_slice(&part.data);
            }
            assert_eq!(received, expected);
        });

        let mut connection = Connection::connect(address).unwrap();
        let queue = Mutex::new(granted_queue(user_hash, 60_000));
        let ledger = Mutex::new(CreditLedger::default());
        let mut file = File::open(&path).unwrap();
        let sent = upload_file_to_peer_shared(
            &mut connection,
            &queue,
            &ledger,
            &user_hash,
            file_hash,
            &mut file,
            data.len() as u64,
            &[(10_000, 70_000)],
        )
        .unwrap();

        assert_eq!(sent, 60_000);
        assert_eq!(ledger.lock().unwrap().uploaded, 60_000);
        assert_eq!(queue.lock().unwrap().active()[0].granted, 60_000);
        peer.join().unwrap();
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn shared_file_upload_releases_locks_while_sending() {
        use std::sync::mpsc;
        use std::sync::Arc;

        let file_hash = [0x62; 16];
        let user_hash = [5; 16];
        // Far larger than the loopback socket buffer so the sender blocks
        // once the peer stops reading until it is released.
        let total = 64u64 * 1024 * 1024;
        let path = std::env::temp_dir().join(format!(
            "lphant-upload-lockfree-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let file = File::create(&path).unwrap();
        file.set_len(total).unwrap();
        drop(file);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (started_tx, started_rx) = mpsc::channel();
        let peer = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let packet = Packet::read(&mut stream).unwrap();
            assert_eq!(packet.command, ClientCommand::SendingPart as u8);
            started_tx.send(()).unwrap();
            // Keep the socket stalled so the uploader sits in send() while
            // the test checks that the global upload locks are available.
            thread::sleep(Duration::from_millis(500));
        });

        let mut connection = Connection::connect(address).unwrap();
        let queue = Arc::new(Mutex::new(granted_queue(user_hash, total)));
        let ledger = Arc::new(Mutex::new(CreditLedger::default()));
        let upload_queue = Arc::clone(&queue);
        let upload_ledger = Arc::clone(&ledger);
        let uploader = thread::spawn(move || {
            let mut file = File::open(&path).unwrap();
            let result = upload_file_to_peer_shared(
                &mut connection,
                &upload_queue,
                &upload_ledger,
                &user_hash,
                file_hash,
                &mut file,
                total,
                &[(0, total)],
            );
            let _ = std::fs::remove_file(path);
            result
        });

        started_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        thread::sleep(Duration::from_millis(50));
        let queue_lock = queue.try_lock();
        let ledger_lock = ledger.try_lock();
        assert!(queue_lock.is_ok(), "upload queue lock held during send");
        assert!(ledger_lock.is_ok(), "credit ledger lock held during send");
        drop(queue_lock);
        drop(ledger_lock);
        assert!(queue.lock().unwrap().active()[0].granted > 0);
        assert!(ledger.lock().unwrap().uploaded > 0);

        // The peer closes after 500 ms; the blocked send fails, which is all
        // this test needs once lock availability has been observed.
        peer.join().unwrap();
        let _ = uploader.join().unwrap();
    }

    #[test]
    fn shared_upload_block_uses_i64_parts_above_four_gib() {
        use crate::protocol::{ClientCommandExt, ProtocolType};
        use std::io::Write as _;

        let file_hash = [0x71; 16];
        let user_hash = [6; 16];
        let start = u32::MAX as u64 + 4_096;
        let end = start + 4_096;
        let path = std::env::temp_dir().join(format!(
            "lphant-upload-i64-{}-{}.part",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut file = File::create(&path).unwrap();
        file.set_len(end).unwrap();
        file.seek(SeekFrom::Start(start)).unwrap();
        file.write_all(b"far-away").unwrap();
        drop(file);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let peer = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let packet = Packet::read(&mut stream).unwrap();
            assert_eq!(packet.protocol, ProtocolType::EMule);
            assert_eq!(packet.command, ClientCommandExt::SendingPartI64 as u8);
            let part = SendingPartI64::parse(&packet.payload).unwrap();
            assert_eq!(part.file_hash, file_hash);
            assert_eq!(part.start, start);
            assert_eq!(part.end, end);
            assert_eq!(&part.data[..8], b"far-away");
            assert!(part.data[8..].iter().all(|&byte| byte == 0));
        });

        let mut connection = Connection::connect(address).unwrap();
        let queue = Mutex::new(granted_queue(user_hash, end - start));
        let ledger = Mutex::new(CreditLedger::default());
        let mut file = File::open(&path).unwrap();
        let sent = upload_block_to_peer_shared(
            &mut connection,
            &queue,
            &ledger,
            &user_hash,
            &mut file,
            UploadBlock {
                file_hash,
                start,
                end,
            },
        )
        .unwrap();

        assert_eq!(sent, 4_096);
        assert_eq!(queue.lock().unwrap().active()[0].granted, 4_096);
        assert_eq!(ledger.lock().unwrap().uploaded, 4_096);
        peer.join().unwrap();
        let _ = std::fs::remove_file(path);
    }
}
