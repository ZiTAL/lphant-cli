//! Sequential block downloader for a single peer.

use std::io;

use lphant_core::partfile::PartFileStore;

use crate::client::{BlockRequest, FileRequest, HashSetRequest, HashSetResponse, SendingPart};
use crate::connection::Connection;
use crate::download::Download;
use crate::protocol::{ClientCommand, BLOCK_SIZE};

/// Requests the file from a peer and writes the received blocks into `store`.
/// Returns the number of chunks that were fetched in this call.
pub fn download_from_peer(
    connection: &mut Connection,
    download: &mut Download,
    store: &mut PartFileStore,
) -> io::Result<usize> {
    download_from_peer_with_progress(connection, download, store, |_| {})
}

/// Like [`download_from_peer`], calling `on_chunk` after every verified
/// chunk so a background transfer can publish progress.
pub fn download_from_peer_with_progress(
    connection: &mut Connection,
    download: &mut Download,
    store: &mut PartFileStore,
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
    store: &mut PartFileStore,
    mut on_chunk: impl FnMut(&Download),
    should_stop: impl Fn() -> bool,
) -> io::Result<usize> {
    if download.chunk_count() > 1 && download.chunk_hashes.len() != download.chunk_count() {
        request_hashset(connection, download)?;
    }
    if download.chunk_count() == 1 && download.chunk_hashes.is_empty() {
        download.chunk_hashes = vec![download.file_hash];
    }

    connection.send(
        &FileRequest {
            file_hash: download.file_hash,
            chunk_status: None,
        }
        .to_packet(),
    )?;

    let mut fetched = 0;
    for index in 0..download.chunk_count() {
        if download.chunk_complete(index) {
            continue;
        }
        if should_stop() {
            return Err(cancelled());
        }
        download_chunk(connection, download, store, index, &should_stop)?;
        fetched += 1;
        on_chunk(download);
    }
    Ok(fetched)
}

/// Requests and verifies the hashset for a multi-chunk download.
pub fn request_hashset(connection: &mut Connection, download: &mut Download) -> io::Result<()> {
    connection.send(
        &HashSetRequest {
            file_hash: download.file_hash,
        }
        .to_packet(),
    )?;

    loop {
        let packet = connection.recv()?;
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

fn download_chunk(
    connection: &mut Connection,
    download: &mut Download,
    store: &mut PartFileStore,
    index: usize,
    should_stop: &dyn Fn() -> bool,
) -> io::Result<()> {
    let (start, end) = download.chunk_range(index);
    let mut offset = start;

    while offset < end {
        if should_stop() {
            return Err(cancelled());
        }
        let block_end = (offset + BLOCK_SIZE).min(end);
        connection.send(
            &BlockRequest {
                file_hash: download.file_hash,
                blocks: vec![(offset as u32, block_end as u32)],
            }
            .to_packet(),
        )?;

        let mut received_until = offset;
        while received_until < block_end {
            let packet = connection.recv()?;
            if packet.command != ClientCommand::SendingPart as u8 {
                continue;
            }
            let part = SendingPart::parse(&packet.payload)?;
            if part.file_hash != download.file_hash {
                continue;
            }
            store.write_at(part.start as u64, &part.data)?;
            download.receive(part.start as u64, part.end as u64);
            received_until = received_until.max(part.end as u64);
        }

        offset = block_end;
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

fn cancelled() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, "transfer cancelled")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::FileStatus;
    use crate::packet::Packet;
    use lphant_core::md4::md4;
    use std::net::TcpListener;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn downloads_one_chunk_from_mock_peer() {
        let data: Vec<u8> = (0..20_000).map(|i| (i * 31 + 7) as u8).collect();
        let chunk_hash = md4(&data);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();

        let peer_data = data.clone();
        let peer = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();

            let request = Packet::read(&mut stream).unwrap();
            assert_eq!(request.command, ClientCommand::FileRequest as u8);

            FileStatus {
                file_hash: Some(chunk_hash),
                chunks: vec![true],
            }
            .to_packet(ClientCommand::FileState as u8)
            .write(&mut stream)
            .unwrap();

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

            let request = Packet::read(&mut stream).unwrap();
            assert_eq!(request.command, ClientCommand::HashSetRequest as u8);
            let mut payload = file_hash.to_vec();
            payload.extend_from_slice(&2u16.to_le_bytes());
            payload.extend_from_slice(&chunk1);
            payload.extend_from_slice(&chunk2);
            Packet::new(ClientCommand::HashSetAnswer as u8, payload)
                .write(&mut stream)
                .unwrap();

            let request = Packet::read(&mut stream).unwrap();
            assert_eq!(request.command, ClientCommand::FileRequest as u8);
            FileStatus {
                file_hash: Some(file_hash),
                chunks: vec![true, true],
            }
            .to_packet(ClientCommand::FileState as u8)
            .write(&mut stream)
            .unwrap();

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
}
