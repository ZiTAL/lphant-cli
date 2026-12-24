//! UDP tracker client (BEP 15).

use std::io;
use std::net::{Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use crate::tracker::{AnnounceEvent, AnnounceRequest, AnnounceResponse, TrackerError, TrackerPeer};

const PROTOCOL_ID: u64 = 0x0417_2710_1980;
const ACTION_CONNECT: u32 = 0;
const ACTION_ANNOUNCE: u32 = 1;
const ACTION_ERROR: u32 = 3;
const MAX_UDP_RESPONSE: usize = 64 * 1024;

static TRANSACTION_ID: AtomicU32 = AtomicU32::new(0x51f1_5eed);

fn next_transaction_id() -> u32 {
    TRANSACTION_ID.fetch_add(1, Ordering::Relaxed)
}

/// Performs one BEP 15 announce against a `udp://host:port` tracker URL.
pub fn announce_udp(
    tracker_url: &str,
    request: &AnnounceRequest,
) -> Result<AnnounceResponse, TrackerError> {
    announce_udp_with_timeout(tracker_url, request, Duration::from_secs(10))
}

/// Like [`announce_udp`], with a caller-chosen timeout for the whole exchange.
pub fn announce_udp_with_timeout(
    tracker_url: &str,
    request: &AnnounceRequest,
    timeout: Duration,
) -> Result<AnnounceResponse, TrackerError> {
    let (host, port) = parse_udp_url(tracker_url)?;
    let addresses: Vec<SocketAddr> = (host.as_str(), port).to_socket_addrs()?.collect();
    let address = addresses
        .into_iter()
        .find(SocketAddr::is_ipv4)
        .ok_or_else(|| TrackerError::InvalidUrl(tracker_url.to_string()))?;
    let bind = if address.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    };
    let socket = UdpSocket::bind(bind)?;
    socket.connect(address)?;
    socket.set_read_timeout(Some(timeout))?;
    socket.set_write_timeout(Some(timeout))?;
    let deadline = Instant::now() + timeout;

    let connect_tx = next_transaction_id();
    let mut connect_request = Vec::with_capacity(16);
    connect_request.extend_from_slice(&PROTOCOL_ID.to_be_bytes());
    connect_request.extend_from_slice(&ACTION_CONNECT.to_be_bytes());
    connect_request.extend_from_slice(&connect_tx.to_be_bytes());
    socket.send(&connect_request)?;
    let mut buffer = [0u8; 2048];
    let (size, _) = socket.recv_from(&mut buffer)?;
    if size < 16 {
        return Err(TrackerError::Invalid(
            "udp tracker connect response too short",
        ));
    }
    let response_action = u32::from_be_bytes(buffer[0..4].try_into().unwrap());
    let response_tx = u32::from_be_bytes(buffer[4..8].try_into().unwrap());
    if response_tx != connect_tx {
        return Err(TrackerError::Invalid("udp tracker transaction mismatch"));
    }
    if response_action == ACTION_ERROR {
        let reason = String::from_utf8_lossy(&buffer[8..size]).into_owned();
        return Err(TrackerError::FailureReason(reason));
    }
    if response_action != ACTION_CONNECT {
        return Err(TrackerError::Invalid(
            "udp tracker unexpected connect action",
        ));
    }
    let connection_id = u64::from_be_bytes(buffer[8..16].try_into().unwrap());

    let announce_tx = next_transaction_id();
    let mut announce_request = Vec::with_capacity(98);
    announce_request.extend_from_slice(&connection_id.to_be_bytes());
    announce_request.extend_from_slice(&ACTION_ANNOUNCE.to_be_bytes());
    announce_request.extend_from_slice(&announce_tx.to_be_bytes());
    announce_request.extend_from_slice(&request.info_hash);
    announce_request.extend_from_slice(&request.peer_id);
    announce_request.extend_from_slice(&request.downloaded.to_be_bytes());
    announce_request.extend_from_slice(&request.left.to_be_bytes());
    announce_request.extend_from_slice(&request.uploaded.to_be_bytes());
    let event = match request.event {
        None => 0u32,
        Some(AnnounceEvent::Completed) => 1,
        Some(AnnounceEvent::Started) => 2,
        Some(AnnounceEvent::Stopped) => 3,
    };
    announce_request.extend_from_slice(&event.to_be_bytes());
    announce_request.extend_from_slice(&0u32.to_be_bytes());
    announce_request.extend_from_slice(&announce_tx.to_be_bytes());
    let num_want: i32 = request
        .numwant
        .map(|value| value.min(i32::MAX as u64) as i32)
        .unwrap_or(-1);
    announce_request.extend_from_slice(&num_want.to_be_bytes());
    announce_request.extend_from_slice(&request.port.to_be_bytes());
    socket.send(&announce_request)?;

    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Err(TrackerError::Io(io::Error::new(
            io::ErrorKind::TimedOut,
            "udp tracker timed out",
        )));
    }
    socket.set_read_timeout(Some(remaining))?;
    let mut response = vec![0u8; MAX_UDP_RESPONSE];
    let (size, _) = socket.recv_from(&mut response)?;
    if size < 8 {
        return Err(TrackerError::Invalid(
            "udp tracker announce response too short",
        ));
    }
    let response_action = u32::from_be_bytes(response[0..4].try_into().unwrap());
    let response_tx = u32::from_be_bytes(response[4..8].try_into().unwrap());
    if response_tx != announce_tx {
        return Err(TrackerError::Invalid("udp tracker transaction mismatch"));
    }
    if response_action == ACTION_ERROR {
        let reason = String::from_utf8_lossy(&response[8..size]).into_owned();
        return Err(TrackerError::FailureReason(reason));
    }
    if response_action != ACTION_ANNOUNCE {
        return Err(TrackerError::Invalid(
            "udp tracker unexpected announce action",
        ));
    }
    if size < 20 {
        return Err(TrackerError::Invalid(
            "udp tracker announce header too short",
        ));
    }
    let interval = u32::from_be_bytes(response[8..12].try_into().unwrap());
    let leechers = u32::from_be_bytes(response[12..16].try_into().unwrap());
    let seeders = u32::from_be_bytes(response[16..20].try_into().unwrap());
    let peer_bytes = &response[20..size];
    if !peer_bytes.len().is_multiple_of(6) {
        return Err(TrackerError::Invalid("udp tracker peers length"));
    }
    let peers = peer_bytes
        .as_chunks::<6>()
        .0
        .iter()
        .map(|chunk| TrackerPeer {
            ip: Ipv4Addr::new(chunk[0], chunk[1], chunk[2], chunk[3]),
            port: u16::from_be_bytes([chunk[4], chunk[5]]),
        })
        .collect();
    Ok(AnnounceResponse {
        interval: u64::from(interval),
        min_interval: None,
        tracker_id: None,
        complete: u64::from(seeders),
        incomplete: u64::from(leechers),
        warning: None,
        peers,
    })
}

fn parse_udp_url(url: &str) -> Result<(String, u16), TrackerError> {
    let rest = url
        .strip_prefix("udp://")
        .ok_or_else(|| TrackerError::UnsupportedScheme(url.to_string()))?;
    let authority = rest.split('/').next().unwrap_or("");
    if authority.is_empty() {
        return Err(TrackerError::InvalidUrl(url.to_string()));
    }
    let (host, port) = if let Some(stripped) = authority.strip_prefix('[') {
        let end = stripped
            .find(']')
            .ok_or_else(|| TrackerError::InvalidUrl(url.to_string()))?;
        let host = builtin_host(&stripped[..end]);
        let rest = &stripped[end + 1..];
        let port = rest
            .strip_prefix(':')
            .ok_or_else(|| TrackerError::InvalidUrl(url.to_string()))?
            .parse::<u16>()
            .map_err(|_| TrackerError::InvalidUrl(url.to_string()))?;
        (host, port)
    } else {
        let (host, port) = authority
            .rsplit_once(':')
            .ok_or_else(|| TrackerError::InvalidUrl(url.to_string()))?;
        if host.is_empty() {
            return Err(TrackerError::InvalidUrl(url.to_string()));
        }
        let port = port
            .parse::<u16>()
            .map_err(|_| TrackerError::InvalidUrl(url.to_string()))?;
        (host.to_string(), port)
    };
    if host.is_empty() || port == 0 {
        return Err(TrackerError::InvalidUrl(url.to_string()));
    }
    Ok((host, port))
}

fn builtin_host(host: &str) -> String {
    host.to_string()
}

/// Dispatches to the HTTP or UDP tracker client based on the URL scheme.
pub fn announce_tracker_with_timeout(
    tracker_url: &str,
    request: &AnnounceRequest,
    timeout: Duration,
) -> Result<AnnounceResponse, TrackerError> {
    if tracker_url.starts_with("http://") {
        crate::tracker::announce_with_timeout(tracker_url, request, timeout)
    } else if tracker_url.starts_with("udp://") {
        announce_udp_with_timeout(tracker_url, request, timeout)
    } else if let Some((scheme, _)) = tracker_url.split_once("://") {
        Err(TrackerError::UnsupportedScheme(scheme.to_string()))
    } else {
        Err(TrackerError::InvalidUrl(tracker_url.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::UdpSocket;
    use std::thread;

    fn sample_request() -> AnnounceRequest {
        let mut request = AnnounceRequest::new([0x11; 20], [0x22; 20], 51413, 3000);
        request.downloaded = 1000;
        request.uploaded = 500;
        request.event = Some(AnnounceEvent::Started);
        request
    }

    #[test]
    fn udp_announce_round_trip_and_peer_parsing() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = server.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let mut buffer = [0u8; 512];
            let (size, from) = server.recv_from(&mut buffer).unwrap();
            assert_eq!(size, 16);
            assert_eq!(
                u64::from_be_bytes(buffer[0..8].try_into().unwrap()),
                PROTOCOL_ID
            );
            assert_eq!(
                u32::from_be_bytes(buffer[8..12].try_into().unwrap()),
                ACTION_CONNECT
            );
            let connect_tx = u32::from_be_bytes(buffer[12..16].try_into().unwrap());
            let mut connect_response = Vec::new();
            connect_response.extend_from_slice(&ACTION_CONNECT.to_be_bytes());
            connect_response.extend_from_slice(&connect_tx.to_be_bytes());
            connect_response.extend_from_slice(&0x1234_5678_9abc_def0u64.to_be_bytes());
            server.send_to(&connect_response, from).unwrap();

            let (size, from) = server.recv_from(&mut buffer).unwrap();
            assert_eq!(size, 98);
            assert_eq!(
                u64::from_be_bytes(buffer[0..8].try_into().unwrap()),
                0x1234_5678_9abc_def0
            );
            assert_eq!(
                u32::from_be_bytes(buffer[8..12].try_into().unwrap()),
                ACTION_ANNOUNCE
            );
            let announce_tx = u32::from_be_bytes(buffer[12..16].try_into().unwrap());
            assert_eq!(&buffer[16..36], &[0x11; 20]);
            assert_eq!(&buffer[36..56], &[0x22; 20]);
            assert_eq!(u64::from_be_bytes(buffer[56..64].try_into().unwrap()), 1000);
            assert_eq!(u64::from_be_bytes(buffer[64..72].try_into().unwrap()), 3000);
            assert_eq!(u64::from_be_bytes(buffer[72..80].try_into().unwrap()), 500);
            assert_eq!(u32::from_be_bytes(buffer[80..84].try_into().unwrap()), 2);
            assert_eq!(
                u16::from_be_bytes(buffer[96..98].try_into().unwrap()),
                51413
            );

            let mut response = Vec::new();
            response.extend_from_slice(&ACTION_ANNOUNCE.to_be_bytes());
            response.extend_from_slice(&announce_tx.to_be_bytes());
            response.extend_from_slice(&900u32.to_be_bytes());
            response.extend_from_slice(&4u32.to_be_bytes());
            response.extend_from_slice(&7u32.to_be_bytes());
            response.extend_from_slice(&[127, 0, 0, 1, 0x1a, 0xe1]);
            server.send_to(&response, from).unwrap();
        });
        let response = announce_udp_with_timeout(
            &format!("udp://{addr}/announce"),
            &sample_request(),
            Duration::from_secs(2),
        )
        .unwrap();
        handle.join().unwrap();
        assert_eq!(response.interval, 900);
        assert_eq!(response.incomplete, 4);
        assert_eq!(response.complete, 7);
        assert_eq!(
            response.peers,
            vec![TrackerPeer {
                ip: Ipv4Addr::new(127, 0, 0, 1),
                port: 6881,
            }]
        );
    }

    #[test]
    fn udp_announce_reports_failure_reason_and_timeout() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = server.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let mut buffer = [0u8; 512];
            let (_, from) = server.recv_from(&mut buffer).unwrap();
            let tx = u32::from_be_bytes(buffer[12..16].try_into().unwrap());
            let mut response = Vec::new();
            response.extend_from_slice(&ACTION_ERROR.to_be_bytes());
            response.extend_from_slice(&tx.to_be_bytes());
            response.extend_from_slice(b"tracker refused");
            server.send_to(&response, from).unwrap();
        });
        let error = announce_udp_with_timeout(
            &format!("udp://{addr}"),
            &sample_request(),
            Duration::from_secs(2),
        )
        .unwrap_err();
        handle.join().unwrap();
        assert!(
            matches!(error, TrackerError::FailureReason(reason) if reason == "tracker refused")
        );

        assert!(matches!(
            announce_udp("https://tracker.example/announce", &sample_request()),
            Err(TrackerError::UnsupportedScheme(_))
        ));
        assert!(matches!(
            parse_udp_url("udp://tracker.example/"),
            Err(TrackerError::InvalidUrl(_))
        ));
    }

    #[test]
    fn announce_tracker_dispatches_by_scheme() {
        let request = sample_request();
        assert!(matches!(
            announce_tracker_with_timeout("ftp://tracker", &request, Duration::from_millis(10)),
            Err(TrackerError::UnsupportedScheme(scheme)) if scheme == "ftp"
        ));
    }
}
