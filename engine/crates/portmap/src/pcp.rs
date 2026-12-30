//! PCP client (RFC 6887) over UDP/5351 for IPv4-mapped mappings.

use std::io;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::PortProtocol;

/// Standard PCP UDP port (shared with NAT-PMP).
pub const PCP_PORT: u16 = 5351;
const VERSION: u8 = 2;
const OP_MAP: u8 = 1;
const RESPONSE_FLAG: u8 = 0x80;
const MAP_DATA_LEN: usize = 36;
const HEADER_LEN: usize = 24;
const MAX_ATTEMPTS: usize = 2;
const ATTEMPT_TIMEOUT: Duration = Duration::from_millis(500);
const INITIAL_BACKOFF: Duration = Duration::from_millis(250);
static NONCE_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Parsed PCP MAP response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PcpMapping {
    pub internal_port: u16,
    pub external_port: u16,
    pub external_ip: Ipv4Addr,
    pub lifetime_secs: u32,
    pub nonce: [u8; 12],
}

fn ipv4_mapped(ip: Ipv4Addr) -> [u8; 16] {
    let octets = ip.octets();
    let mut out = [0u8; 16];
    out[10] = 0xFF;
    out[11] = 0xFF;
    out[12..16].copy_from_slice(&octets);
    out
}

fn decode_ipv4_mapped(bytes: &[u8]) -> Result<Ipv4Addr, String> {
    if bytes.len() != 16 || bytes[..10] != [0u8; 10] || bytes[10] != 0xFF || bytes[11] != 0xFF {
        return Err("PCP address is not IPv4-mapped".to_string());
    }
    Ok(Ipv4Addr::new(bytes[12], bytes[13], bytes[14], bytes[15]))
}

fn protocol_number(protocol: PortProtocol) -> u8 {
    match protocol {
        PortProtocol::Tcp => 6,
        PortProtocol::Udp => 17,
    }
}

/// Generates a fresh 12-byte PCP mapping nonce.
pub fn random_nonce() -> [u8; 12] {
    let counter = NONCE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos() as u64)
        .unwrap_or(0);
    let pid = u64::from(std::process::id());
    let first = nanos ^ counter.rotate_left(17) ^ pid;
    let second = first.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (first >> 29);
    let mut nonce = [0u8; 12];
    nonce[..8].copy_from_slice(&first.to_le_bytes());
    nonce[8..12].copy_from_slice(&(second as u32).to_le_bytes());
    nonce
}

/// Encodes a PCP MAP request (60 bytes).
pub fn encode_map_request(
    nonce: [u8; 12],
    protocol: PortProtocol,
    internal_port: u16,
    suggested_external_port: u16,
    lifetime_secs: u32,
    client_ip: Ipv4Addr,
) -> [u8; HEADER_LEN + MAP_DATA_LEN] {
    let mut packet = [0u8; HEADER_LEN + MAP_DATA_LEN];
    packet[0] = VERSION;
    packet[1] = OP_MAP;
    packet[4..8].copy_from_slice(&lifetime_secs.to_be_bytes());
    packet[8..24].copy_from_slice(&ipv4_mapped(client_ip));
    packet[HEADER_LEN..HEADER_LEN + 12].copy_from_slice(&nonce);
    packet[HEADER_LEN + 12] = protocol_number(protocol);
    packet[HEADER_LEN + 16..HEADER_LEN + 18].copy_from_slice(&internal_port.to_be_bytes());
    packet[HEADER_LEN + 18..HEADER_LEN + 20]
        .copy_from_slice(&suggested_external_port.to_be_bytes());
    packet
}

fn result_error(result: u8) -> String {
    let reason = match result {
        1 => "unsupported version",
        2 => "not authorized",
        3 => "malformed request",
        4 => "unsupported opcode",
        5 => "unsupported option",
        6 => "malformed option",
        7 => "network failure",
        8 => "no resources",
        9 => "unsupported protocol",
        10 => "user exhausted quota",
        11 => "cannot provide external address",
        12 => "address mismatch",
        13 => "excessive remote peers",
        _ => "unknown error",
    };
    format!("PCP result {result} ({reason})")
}

/// Parses and validates a PCP MAP response against the request nonce,
/// protocol and internal port.
pub fn parse_map_response(
    bytes: &[u8],
    expected_nonce: [u8; 12],
    protocol: PortProtocol,
    expected_internal_port: u16,
) -> Result<PcpMapping, String> {
    if bytes.len() < HEADER_LEN + MAP_DATA_LEN {
        return Err("PCP response too short".to_string());
    }
    if bytes[0] != VERSION {
        return Err(format!("unsupported PCP version {}", bytes[0]));
    }
    if bytes[1] != RESPONSE_FLAG | OP_MAP {
        return Err(format!("unexpected PCP opcode byte 0x{:02x}", bytes[1]));
    }
    if bytes[3] != 0 {
        return Err(result_error(bytes[3]));
    }
    let lifetime_secs = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let nonce: [u8; 12] = bytes[HEADER_LEN..HEADER_LEN + 12]
        .try_into()
        .map_err(|_| "invalid PCP nonce".to_string())?;
    if nonce != expected_nonce {
        return Err("PCP nonce mismatch".to_string());
    }
    if bytes[HEADER_LEN + 12] != protocol_number(protocol) {
        return Err("PCP protocol mismatch".to_string());
    }
    let internal_port = u16::from_be_bytes([bytes[HEADER_LEN + 16], bytes[HEADER_LEN + 17]]);
    if internal_port != expected_internal_port {
        return Err(format!(
            "PCP mapped unexpected internal port {internal_port}"
        ));
    }
    let external_port = u16::from_be_bytes([bytes[HEADER_LEN + 18], bytes[HEADER_LEN + 19]]);
    let external_ip = decode_ipv4_mapped(&bytes[HEADER_LEN + 20..HEADER_LEN + 36])?;
    Ok(PcpMapping {
        internal_port,
        external_port,
        external_ip,
        lifetime_secs,
        nonce,
    })
}

/// Blocking PCP client bound to one gateway.
#[derive(Debug, Clone)]
pub struct PcpClient {
    gateway: SocketAddr,
    local_ip: Ipv4Addr,
    attempt_timeout: Duration,
    attempts: usize,
}

impl PcpClient {
    pub fn new(gateway: Ipv4Addr, local_ip: Ipv4Addr) -> Self {
        Self {
            gateway: SocketAddr::from((gateway, PCP_PORT)),
            local_ip,
            attempt_timeout: ATTEMPT_TIMEOUT,
            attempts: MAX_ATTEMPTS,
        }
    }

    pub fn with_endpoint(
        gateway: SocketAddr,
        local_ip: Ipv4Addr,
        attempt_timeout: Duration,
        attempts: usize,
    ) -> Self {
        Self {
            gateway,
            local_ip,
            attempt_timeout,
            attempts: attempts.max(1),
        }
    }

    pub fn gateway(&self) -> SocketAddr {
        self.gateway
    }

    fn exchange(
        &self,
        request: &[u8],
        nonce: [u8; 12],
        protocol: PortProtocol,
        internal_port: u16,
    ) -> Result<PcpMapping, String> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
            .map_err(|error| format!("bind udp: {error}"))?;
        let mut backoff = INITIAL_BACKOFF;
        let mut buffer = [0u8; 256];
        for attempt in 0..self.attempts {
            socket
                .send_to(request, self.gateway)
                .map_err(|error| format!("send PCP: {error}"))?;
            let deadline = Instant::now() + self.attempt_timeout;
            loop {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    break;
                }
                let slice = remaining.min(Duration::from_millis(200));
                socket
                    .set_read_timeout(Some(slice))
                    .map_err(|error| format!("PCP timeout: {error}"))?;
                match socket.recv_from(&mut buffer) {
                    Ok((len, sender)) => {
                        if sender.ip() != self.gateway.ip() {
                            continue;
                        }
                        let bytes = &buffer[..len];
                        if bytes.len() >= 2
                            && bytes[0] == VERSION
                            && bytes[1] == RESPONSE_FLAG | OP_MAP
                        {
                            return parse_map_response(bytes, nonce, protocol, internal_port);
                        }
                    }
                    Err(error)
                        if matches!(
                            error.kind(),
                            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                        ) =>
                    {
                        if Instant::now() >= deadline {
                            break;
                        }
                    }
                    Err(error) => return Err(format!("receive PCP: {error}")),
                }
            }
            if attempt + 1 < self.attempts {
                thread::sleep(backoff);
                backoff = backoff.saturating_mul(2);
            }
        }
        Err(format!(
            "PCP request to {} timed out after {} attempts",
            self.gateway, self.attempts
        ))
    }

    pub fn map_port(
        &self,
        protocol: PortProtocol,
        internal_port: u16,
        suggested_external_port: u16,
        lifetime_secs: u32,
    ) -> Result<PcpMapping, String> {
        let nonce = random_nonce();
        let request = encode_map_request(
            nonce,
            protocol,
            internal_port,
            suggested_external_port,
            lifetime_secs,
            self.local_ip,
        );
        self.exchange(&request, nonce, protocol, internal_port)
    }

    pub fn delete_port(
        &self,
        protocol: PortProtocol,
        internal_port: u16,
        external_port: u16,
        nonce: [u8; 12],
    ) -> Result<(), String> {
        let request = encode_map_request(
            nonce,
            protocol,
            internal_port,
            external_port,
            0,
            self.local_ip,
        );
        self.exchange(&request, nonce, protocol, internal_port)
            .map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_request_layout_and_response_parser() {
        let nonce = [0x11; 12];
        let request = encode_map_request(
            nonce,
            PortProtocol::Tcp,
            4662,
            4663,
            3600,
            Ipv4Addr::new(192, 168, 2, 25),
        );
        assert_eq!(request.len(), 60);
        assert_eq!(request[0], 2);
        assert_eq!(request[1], 1);
        assert_eq!(&request[4..8], &3600u32.to_be_bytes());
        assert_eq!(&request[18..20], &[0xFF, 0xFF]);
        assert_eq!(&request[20..24], &[192, 168, 2, 25]);
        assert_eq!(&request[24..36], &nonce);
        assert_eq!(request[36], 6);
        assert_eq!(&request[40..42], &4662u16.to_be_bytes());
        assert_eq!(&request[42..44], &4663u16.to_be_bytes());

        let mut response = request;
        response[1] = 0x81;
        response[3] = 0;
        response[4..8].copy_from_slice(&1800u32.to_be_bytes());
        response[42..44].copy_from_slice(&51414u16.to_be_bytes());
        // Assigned external IPv4-mapped 203.0.113.9.
        response[44..60].copy_from_slice(&ipv4_mapped(Ipv4Addr::new(203, 0, 113, 9)));
        let parsed = parse_map_response(&response, nonce, PortProtocol::Tcp, 4662).unwrap();
        assert_eq!(parsed.external_port, 51414);
        assert_eq!(parsed.external_ip, Ipv4Addr::new(203, 0, 113, 9));
        assert_eq!(parsed.lifetime_secs, 1800);
        assert_eq!(parsed.nonce, nonce);

        response[3] = 8;
        assert!(
            parse_map_response(&response, nonce, PortProtocol::Tcp, 4662)
                .unwrap_err()
                .contains("no resources")
        );
    }

    #[test]
    fn pcp_client_maps_and_deletes_against_udp_mock() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let server_addr = server.local_addr().unwrap();
        let worker = thread::spawn(move || {
            let mut buffer = [0u8; 64];
            for lifetime in [3600u32, 0u32] {
                let (len, from) = server.recv_from(&mut buffer).unwrap();
                assert_eq!(len, 60);
                let mut response = buffer[..len].to_vec();
                response[1] = 0x81;
                response[3] = 0;
                response[4..8].copy_from_slice(&lifetime.to_be_bytes());
                response[42..44].copy_from_slice(&40000u16.to_be_bytes());
                response[44..60].copy_from_slice(&ipv4_mapped(Ipv4Addr::new(198, 51, 100, 7)));
                server.send_to(&response, from).unwrap();
            }
        });
        let client = PcpClient::with_endpoint(
            server_addr,
            Ipv4Addr::new(127, 0, 0, 1),
            Duration::from_millis(300),
            2,
        );
        let mapping = client
            .map_port(PortProtocol::Udp, 4672, 4672, 3600)
            .unwrap();
        assert_eq!(mapping.external_port, 40000);
        client
            .delete_port(PortProtocol::Udp, 4672, 40000, mapping.nonce)
            .unwrap();
        worker.join().unwrap();
    }
}
