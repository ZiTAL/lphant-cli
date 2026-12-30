//! NAT-PMP client (RFC 6886) over UDP/5351.
//!
//! Only the IPv4 operations needed by the engine are implemented: request
//! the external address, create/renew a TCP or UDP mapping, and delete it
//! (mapping with lifetime 0).

use std::io;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

use crate::PortProtocol;

/// Standard NAT-PMP UDP port.
pub const NATPMP_PORT: u16 = 5351;
const VERSION: u8 = 0;
const OP_EXTERNAL_ADDRESS: u8 = 0;
const OP_MAP_UDP: u8 = 1;
const OP_MAP_TCP: u8 = 2;
const RESPONSE_FLAG: u8 = 0x80;
const MAX_ATTEMPTS: usize = 3;
const ATTEMPT_TIMEOUT: Duration = Duration::from_millis(500);
const INITIAL_BACKOFF: Duration = Duration::from_millis(250);

/// Parsed response to an external-address request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NatPmpExternal {
    pub external_ip: Ipv4Addr,
    pub epoch: u32,
}

/// Parsed response to a port-mapping request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NatPmpMapping {
    pub internal_port: u16,
    pub external_port: u16,
    pub lifetime_secs: u32,
}

/// Encodes an external-address request (version 0, opcode 0).
pub fn encode_external_address_request() -> [u8; 2] {
    [VERSION, OP_EXTERNAL_ADDRESS]
}

/// Encodes a port-mapping request (12 bytes).
pub fn encode_map_request(
    protocol: PortProtocol,
    internal_port: u16,
    suggested_external_port: u16,
    lifetime_secs: u32,
) -> [u8; 12] {
    let opcode = match protocol {
        PortProtocol::Udp => OP_MAP_UDP,
        PortProtocol::Tcp => OP_MAP_TCP,
    };
    let mut packet = [0u8; 12];
    packet[0] = VERSION;
    packet[1] = opcode;
    packet[4..6].copy_from_slice(&internal_port.to_be_bytes());
    packet[6..8].copy_from_slice(&suggested_external_port.to_be_bytes());
    packet[8..12].copy_from_slice(&lifetime_secs.to_be_bytes());
    packet
}

fn result_error(result: u16) -> String {
    let reason = match result {
        1 => "unsupported version",
        2 => "not authorized / refused",
        3 => "network failure",
        4 => "out of resources",
        5 => "unsupported opcode",
        _ => "unknown error",
    };
    format!("NAT-PMP result {result} ({reason})")
}

fn check_response_header(bytes: &[u8], expected_opcode: u8) -> Result<(), String> {
    if bytes.len() < 4 {
        return Err("NAT-PMP response too short".to_string());
    }
    if bytes[0] != VERSION {
        return Err(format!("unsupported NAT-PMP version {}", bytes[0]));
    }
    if bytes[1] != expected_opcode | RESPONSE_FLAG {
        return Err(format!("unexpected NAT-PMP opcode 0x{:02x}", bytes[1]));
    }
    let result = u16::from_be_bytes([bytes[2], bytes[3]]);
    if result != 0 {
        return Err(result_error(result));
    }
    Ok(())
}

/// Parses and validates an external-address response.
pub fn parse_external_address_response(bytes: &[u8]) -> Result<NatPmpExternal, String> {
    check_response_header(bytes, OP_EXTERNAL_ADDRESS)?;
    if bytes.len() < 12 {
        return Err("NAT-PMP external address response too short".to_string());
    }
    let epoch = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let external_ip = Ipv4Addr::new(bytes[8], bytes[9], bytes[10], bytes[11]);
    Ok(NatPmpExternal { external_ip, epoch })
}

/// Parses and validates a port-mapping response for `protocol` and
/// `expected_internal_port`.
pub fn parse_map_response(
    bytes: &[u8],
    protocol: PortProtocol,
    expected_internal_port: u16,
) -> Result<NatPmpMapping, String> {
    let opcode = match protocol {
        PortProtocol::Udp => OP_MAP_UDP,
        PortProtocol::Tcp => OP_MAP_TCP,
    };
    check_response_header(bytes, opcode)?;
    if bytes.len() < 16 {
        return Err("NAT-PMP mapping response too short".to_string());
    }
    let internal_port = u16::from_be_bytes([bytes[8], bytes[9]]);
    if internal_port != expected_internal_port {
        return Err(format!(
            "NAT-PMP mapped unexpected internal port {internal_port}"
        ));
    }
    let external_port = u16::from_be_bytes([bytes[10], bytes[11]]);
    let lifetime_secs = u32::from_be_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
    Ok(NatPmpMapping {
        internal_port,
        external_port,
        lifetime_secs,
    })
}

/// Blocking NAT-PMP client bound to one gateway.
#[derive(Debug, Clone)]
pub struct NatPmpClient {
    gateway: SocketAddr,
    attempt_timeout: Duration,
    attempts: usize,
}

impl NatPmpClient {
    pub fn new(gateway: Ipv4Addr) -> Self {
        Self {
            gateway: SocketAddr::from((gateway, NATPMP_PORT)),
            attempt_timeout: ATTEMPT_TIMEOUT,
            attempts: MAX_ATTEMPTS,
        }
    }

    /// Creates a client with a custom target and timing (used by tests and
    /// non-standard gateways).
    pub fn with_endpoint(gateway: SocketAddr, attempt_timeout: Duration, attempts: usize) -> Self {
        Self {
            gateway,
            attempt_timeout,
            attempts: attempts.max(1),
        }
    }

    pub fn gateway(&self) -> SocketAddr {
        self.gateway
    }

    fn exchange(&self, request: &[u8], expected_opcode: u8) -> Result<Vec<u8>, String> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
            .map_err(|error| format!("bind udp: {error}"))?;
        let mut backoff = INITIAL_BACKOFF;
        let mut buffer = [0u8; 64];
        for attempt in 0..self.attempts {
            socket
                .send_to(request, self.gateway)
                .map_err(|error| format!("send NAT-PMP: {error}"))?;
            let deadline = Instant::now() + self.attempt_timeout;
            loop {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    break;
                }
                let slice = remaining.min(Duration::from_millis(200));
                socket
                    .set_read_timeout(Some(slice))
                    .map_err(|error| format!("NAT-PMP timeout: {error}"))?;
                match socket.recv_from(&mut buffer) {
                    Ok((len, sender)) => {
                        if sender.ip() != self.gateway.ip() {
                            continue;
                        }
                        let bytes = &buffer[..len];
                        if bytes.len() >= 2
                            && bytes[0] == VERSION
                            && bytes[1] == expected_opcode | RESPONSE_FLAG
                        {
                            return Ok(bytes.to_vec());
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
                    Err(error) => return Err(format!("receive NAT-PMP: {error}")),
                }
            }
            if attempt + 1 < self.attempts {
                thread::sleep(backoff);
                backoff = backoff.saturating_mul(2);
            }
        }
        Err(format!(
            "NAT-PMP request to {} timed out after {} attempts",
            self.gateway, self.attempts
        ))
    }

    pub fn external_address(&self) -> Result<NatPmpExternal, String> {
        let response = self.exchange(&encode_external_address_request(), OP_EXTERNAL_ADDRESS)?;
        parse_external_address_response(&response)
    }

    pub fn map_port(
        &self,
        protocol: PortProtocol,
        internal_port: u16,
        suggested_external_port: u16,
        lifetime_secs: u32,
    ) -> Result<NatPmpMapping, String> {
        let request = encode_map_request(
            protocol,
            internal_port,
            suggested_external_port,
            lifetime_secs,
        );
        let opcode = match protocol {
            PortProtocol::Udp => OP_MAP_UDP,
            PortProtocol::Tcp => OP_MAP_TCP,
        };
        let response = self.exchange(&request, opcode)?;
        parse_map_response(&response, protocol, internal_port)
    }

    pub fn delete_port(
        &self,
        protocol: PortProtocol,
        internal_port: u16,
        external_port: u16,
    ) -> Result<NatPmpMapping, String> {
        self.map_port(protocol, internal_port, external_port, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    fn response_external(ip: [u8; 4]) -> [u8; 12] {
        let mut bytes = [0u8; 12];
        bytes[1] = 0x80;
        bytes[4..8].copy_from_slice(&42u32.to_be_bytes());
        bytes[8..12].copy_from_slice(&ip);
        bytes
    }

    fn response_map(opcode: u8, internal: u16, external: u16, lifetime: u32) -> [u8; 16] {
        let mut bytes = [0u8; 16];
        bytes[1] = opcode | 0x80;
        bytes[4..8].copy_from_slice(&7u32.to_be_bytes());
        bytes[8..10].copy_from_slice(&internal.to_be_bytes());
        bytes[10..12].copy_from_slice(&external.to_be_bytes());
        bytes[12..16].copy_from_slice(&lifetime.to_be_bytes());
        bytes
    }

    #[test]
    fn encodes_external_and_map_requests() {
        assert_eq!(encode_external_address_request(), [0, 0]);
        assert_eq!(
            encode_map_request(PortProtocol::Tcp, 4662, 4662, 3600),
            [0, 2, 0, 0, 0x12, 0x36, 0x12, 0x36, 0, 0, 0x0e, 0x10]
        );
        assert_eq!(
            encode_map_request(PortProtocol::Udp, 4672, 0, 0),
            [0, 1, 0, 0, 0x12, 0x40, 0, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn parses_responses_and_errors() {
        let external =
            parse_external_address_response(&response_external([203, 0, 113, 9])).unwrap();
        assert_eq!(external.external_ip, Ipv4Addr::new(203, 0, 113, 9));
        assert_eq!(external.epoch, 42);

        let mapping =
            parse_map_response(&response_map(2, 4662, 4662, 3600), PortProtocol::Tcp, 4662)
                .unwrap();
        assert_eq!(mapping.external_port, 4662);
        assert_eq!(mapping.lifetime_secs, 3600);

        let mut refused = response_external([1, 2, 3, 4]);
        refused[3] = 2;
        let error = parse_external_address_response(&refused).unwrap_err();
        assert!(error.contains("not authorized"), "{error}");

        let mut wrong_port = response_map(2, 1234, 1234, 60);
        assert!(parse_map_response(&wrong_port, PortProtocol::Tcp, 4662).is_err());
        wrong_port[3] = 4;
        assert!(parse_map_response(&wrong_port, PortProtocol::Tcp, 1234).is_err());
    }

    #[test]
    fn client_maps_and_deletes_through_mock_gateway() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let mut buffer = [0u8; 32];
            // External address request.
            let (len, sender) = server.recv_from(&mut buffer).unwrap();
            assert_eq!(&buffer[..len], &encode_external_address_request());
            server
                .send_to(&response_external([198, 51, 100, 7]), sender)
                .unwrap();
            // Map TCP.
            let (len, sender) = server.recv_from(&mut buffer).unwrap();
            assert_eq!(
                &buffer[..len],
                &encode_map_request(PortProtocol::Tcp, 4662, 4662, 1800)
            );
            server
                .send_to(&response_map(2, 4662, 4662, 1800), sender)
                .unwrap();
            // Delete (lifetime 0).
            let (len, sender) = server.recv_from(&mut buffer).unwrap();
            assert_eq!(
                &buffer[..len],
                &encode_map_request(PortProtocol::Tcp, 4662, 4662, 0)
            );
            server
                .send_to(&response_map(2, 4662, 4662, 0), sender)
                .unwrap();
        });
        let client = NatPmpClient::with_endpoint(address, Duration::from_millis(500), 2);
        let external = client.external_address().unwrap();
        assert_eq!(external.external_ip, Ipv4Addr::new(198, 51, 100, 7));
        let mapping = client
            .map_port(PortProtocol::Tcp, 4662, 4662, 1800)
            .unwrap();
        assert_eq!(mapping.lifetime_secs, 1800);
        client.delete_port(PortProtocol::Tcp, 4662, 4662).unwrap();
        handle.join().unwrap();
    }

    #[test]
    fn client_retries_after_timeout() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let address = server.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let mut buffer = [0u8; 32];
            let (_, _) = server.recv_from(&mut buffer).unwrap();
            // Drop the first request and answer the second.
            let (_, sender) = server.recv_from(&mut buffer).unwrap();
            server
                .send_to(&response_external([192, 0, 2, 1]), sender)
                .unwrap();
        });
        let client = NatPmpClient::with_endpoint(address, Duration::from_millis(80), 3);
        let external = client.external_address().unwrap();
        assert_eq!(external.external_ip, Ipv4Addr::new(192, 0, 2, 1));
        handle.join().unwrap();
    }
}
