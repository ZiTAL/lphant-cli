//! Bridge used by hybrid eDonkey + BitTorrent transfers.

use std::io;
use std::sync::Arc;

use lphant_core::partfile::BlockStore;

use crate::download::Download;

/// Shared file state owned by the hybrid engine and used by the eDonkey
/// worker for writes, progress synchronisation and verification.
pub trait SharedDownload: Send + Sync {
    fn size(&self) -> u64;
    fn write_from_edk(&self, offset: u64, data: &[u8]) -> io::Result<()>;
    fn read_at(&self, offset: u64, len: usize) -> io::Result<Vec<u8>>;
    fn set_chunk_hashes(&self, hashes: &[[u8; 16]]);
    fn sync_download(&self, download: &mut Download);
    fn error(&self) -> Option<String>;

    /// Optional coarse claim so the BitTorrent side avoids an eDonkey chunk
    /// currently being downloaded.
    fn claim_edk_chunk(&self, _index: usize) {}
    fn release_edk_chunk(&self, _index: usize) {}
}

/// `BlockStore` adapter handing eDonkey writes to a [`SharedDownload`].
pub struct SharedBlockStore {
    shared: Arc<dyn SharedDownload>,
}

impl SharedBlockStore {
    pub fn new(shared: Arc<dyn SharedDownload>) -> Self {
        Self { shared }
    }
}

impl BlockStore for SharedBlockStore {
    fn write_at(&mut self, offset: u64, data: &[u8]) -> io::Result<()> {
        self.shared.write_from_edk(offset, data)
    }

    fn read_at(&mut self, offset: u64, len: usize) -> io::Result<Vec<u8>> {
        self.shared.read_at(offset, len)
    }

    fn set_len(&mut self, len: u64) -> io::Result<()> {
        if len != self.shared.size() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "shared download size {} does not match requested {len}",
                    self.shared.size()
                ),
            ));
        }
        Ok(())
    }

    fn len(&self) -> u64 {
        self.shared.size()
    }
}
