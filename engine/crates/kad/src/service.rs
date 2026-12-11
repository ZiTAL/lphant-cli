//! Background Kad service used by the engine CLI.
//!
//! Owns a [`KadNode`] behind a mutex and runs its receive/dispatch loop on
//! a dedicated thread. This is the "UDP loop" from roadmap M7: incoming
//! Kad packets are parsed, answered and folded into the routing table and
//! value store without the CLI having to poll.

use std::io;
use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::id::NodeId;
use crate::node::KadNode;
use crate::values::KadValue;

/// Snapshot of a running Kad node for `kad status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KadStatus {
    pub addr: SocketAddr,
    pub id: NodeId,
    pub nodes: usize,
    pub value_keys: usize,
}

/// A [`KadNode`] with a background receive loop.
pub struct KadService {
    node: Arc<Mutex<KadNode>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    addr: SocketAddr,
    id: NodeId,
}

impl KadService {
    /// Binds the UDP socket and starts the receive loop.
    pub fn start(local_id: NodeId, addr: impl ToSocketAddrs) -> io::Result<Self> {
        let node = KadNode::bind(local_id, addr)?;
        node.set_nonblocking(true)?;
        let addr = node.local_addr()?;
        let node = Arc::new(Mutex::new(node));
        let stop = Arc::new(AtomicBool::new(false));

        let thread_node = Arc::clone(&node);
        let thread_stop = Arc::clone(&stop);
        let thread = thread::Builder::new()
            .name("lphant-kad".to_string())
            .spawn(move || {
                while !thread_stop.load(Ordering::Relaxed) {
                    let mut node = lock(&thread_node);
                    match node.receive() {
                        Ok(Some((message, from))) => {
                            let _ = node.handle(message, from);
                        }
                        Ok(None) => {
                            drop(node);
                            thread::sleep(Duration::from_millis(2));
                        }
                        Err(_) => {
                            drop(node);
                            thread::sleep(Duration::from_millis(20));
                        }
                    }
                }
            })?;

        Ok(Self {
            node,
            stop,
            thread: Some(thread),
            addr,
            id: local_id,
        })
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.addr
    }

    pub fn local_id(&self) -> NodeId {
        self.id
    }

    /// Runs `f` with exclusive access to the node.
    pub fn with_node<R>(&self, f: impl FnOnce(&mut KadNode) -> R) -> R {
        f(&mut lock(&self.node))
    }

    pub fn status(&self) -> KadStatus {
        self.with_node(|node| KadStatus {
            addr: self.addr,
            id: self.id,
            nodes: node.node_count(),
            value_keys: node.value_key_count(),
        })
    }

    /// Sends a bootstrap request to a seed node.
    pub fn bootstrap(&self, addr: SocketAddr) -> io::Result<()> {
        self.with_node(|node| node.bootstrap_addr(addr))
    }

    /// Asks the closest known contacts for the values stored under `key`.
    /// Returns how many requests were sent.
    pub fn get_peers(&self, key: NodeId) -> io::Result<usize> {
        self.with_node(|node| {
            let contacts = node.closest(&key, 8);
            for contact in &contacts {
                node.get_peers(&key, contact)?;
            }
            Ok(contacts.len())
        })
    }

    /// Publishes a value to the closest known contacts. Returns how many
    /// requests were sent.
    pub fn publish(&self, key: NodeId, value: KadValue) -> io::Result<usize> {
        self.with_node(|node| {
            let contacts = node.closest(&key, 8);
            for contact in &contacts {
                node.publish(&key, value.clone(), contact)?;
            }
            Ok(contacts.len())
        })
    }
}

impl Drop for KadService {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn lock(node: &Arc<Mutex<KadNode>>) -> MutexGuard<'_, KadNode> {
    node.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(byte: u8) -> NodeId {
        NodeId([byte; 16])
    }

    fn wait_for<F: Fn() -> bool>(condition: F) -> bool {
        for _ in 0..100 {
            if condition() {
                return true;
            }
            thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[test]
    fn background_loop_answers_bootstrap_and_learns_contacts() {
        let a = KadService::start(id(0x11), "127.0.0.1:0").unwrap();
        let b = KadService::start(id(0x22), "127.0.0.1:0").unwrap();

        a.bootstrap(b.local_addr()).unwrap();
        assert!(wait_for(|| b.status().nodes >= 1));
        assert!(wait_for(|| a.status().nodes >= 1));

        let status = a.status();
        assert_eq!(status.id, id(0x11));
        assert_eq!(status.addr, a.local_addr());
    }

    #[test]
    fn get_peers_without_contacts_sends_nothing() {
        let node = KadService::start(id(0x33), "127.0.0.1:0").unwrap();
        assert_eq!(node.get_peers(id(0x44)).unwrap(), 0);
        assert_eq!(node.status().value_keys, 0);
    }
}
