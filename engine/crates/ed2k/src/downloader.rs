//! Sequential block downloader for a single peer.

use std::io;

use lphant_core::partfile::PartFileStore;

use crate::client::{BlockRequest, FileRequest, SendingPart};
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
        download_chunk(connection, download, store, index)?;
        fetched += 1;
    }
    Ok(fetched)
}

fn download_chunk(
    connection: &mut Connection,
    download: &mut Download,
    store: &mut PartFileStore,
    index: usize,
) -> io::Result<()> {
    let (start, end) = download.chunk_range(index);
    let mut offset = start;

    while offset < end {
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
}
