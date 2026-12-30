//! NAT-PMP (RFC 6886) and UPnP IGD port forwarding for the Lphant engine.
//!
//! The public [`PortForwardService`] owns a background worker that discovers
//! the IPv4 gateway, prefers NAT-PMP and falls back to UPnP IGD, renews leases
//! before they expire, retries after failures and deletes its mappings on
//! shutdown. The current state is exposed through [`PortForwardService::status`].

mod natpmp;
mod pcp;
mod route;
mod upnp;

use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub use natpmp::{
    encode_external_address_request, encode_map_request, parse_external_address_response,
    parse_map_response, NatPmpClient, NatPmpExternal, NatPmpMapping, NATPMP_PORT,
};
pub use pcp::{
    encode_map_request as encode_pcp_map_request, parse_map_response as parse_pcp_map_response,
    PcpClient, PcpMapping, PCP_PORT,
};
pub use route::{default_gateway_ipv4, local_ipv4, local_ipv4_for, parse_default_gateway};
pub use upnp::{HttpUrl, UpnpGateway};

/// Transport protocol for a forwarded port.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PortProtocol {
    Tcp,
    Udp,
}

impl PortProtocol {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tcp => "TCP",
            Self::Udp => "UDP",
        }
    }

    pub fn as_upnp(self) -> &'static str {
        match self {
            Self::Tcp => "TCP",
            Self::Udp => "UDP",
        }
    }
}

/// A port mapping to install on the gateway.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortRequest {
    pub protocol: PortProtocol,
    pub internal_port: u16,
    /// `0` asks the gateway to use `internal_port`.
    pub external_port: u16,
    pub description: String,
}

impl PortRequest {
    pub fn new(protocol: PortProtocol, port: u16, description: impl Into<String>) -> Self {
        Self {
            protocol,
            internal_port: port,
            external_port: port,
            description: description.into(),
        }
    }
}

/// Active gateway backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingBackend {
    NatPmp,
    Pcp,
    Upnp,
}

impl MappingBackend {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NatPmp => "NAT-PMP",
            Self::Pcp => "PCP",
            Self::Upnp => "UPnP",
        }
    }
}

/// One installed mapping (as reported by the gateway).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappedPort {
    pub protocol: PortProtocol,
    pub internal_port: u16,
    pub external_port: u16,
    pub description: String,
    pub lease_secs: u32,
}

/// Snapshot of the port-forwarding service state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PortForwardStatus {
    pub enabled: bool,
    pub running: bool,
    pub backend: Option<MappingBackend>,
    pub gateway: Option<Ipv4Addr>,
    pub local_ip: Option<Ipv4Addr>,
    pub external_ip: Option<Ipv4Addr>,
    pub mappings: Vec<MappedPort>,
    pub last_error: Option<String>,
}

const REQUESTED_LEASE_SECS: u32 = 3600;
const RETRY_DELAY: Duration = Duration::from_secs(60);
const STOP_POLL: Duration = Duration::from_millis(100);
const SSDP_TIMEOUT: Duration = Duration::from_millis(2200);

enum Backend {
    NatPmp {
        gateway: Ipv4Addr,
        client: NatPmpClient,
        local_ip: Option<Ipv4Addr>,
        external_ip: Option<Ipv4Addr>,
        mappings: Vec<MappedPort>,
    },
    Pcp {
        gateway: Ipv4Addr,
        client: PcpClient,
        local_ip: Ipv4Addr,
        external_ip: Option<Ipv4Addr>,
        leases: Vec<PcpLease>,
    },
    Upnp {
        gateway: Option<Ipv4Addr>,
        client: UpnpGateway,
        local_ip: Ipv4Addr,
        external_ip: Option<Ipv4Addr>,
        mappings: Vec<MappedPort>,
    },
}

type PcpLease = (MappedPort, [u8; 12]);
type Renewal = (Option<Ipv4Addr>, Vec<MappedPort>, Option<Vec<PcpLease>>);

fn mappings_of(leases: &[PcpLease]) -> Vec<MappedPort> {
    leases.iter().map(|(mapping, _)| mapping.clone()).collect()
}

struct BackendSnapshot {
    backend: Backend,
    renew_after: Duration,
}

impl Backend {
    fn backend_kind(&self) -> MappingBackend {
        match self {
            Self::NatPmp { .. } => MappingBackend::NatPmp,
            Self::Pcp { .. } => MappingBackend::Pcp,
            Self::Upnp { .. } => MappingBackend::Upnp,
        }
    }

    fn gateway(&self) -> Option<Ipv4Addr> {
        match self {
            Self::NatPmp { gateway, .. } => Some(*gateway),
            Self::Pcp { gateway, .. } => Some(*gateway),
            Self::Upnp { gateway, .. } => *gateway,
        }
    }

    fn local_ip(&self) -> Option<Ipv4Addr> {
        match self {
            Self::NatPmp { local_ip, .. } => *local_ip,
            Self::Pcp { local_ip, .. } => Some(*local_ip),
            Self::Upnp { local_ip, .. } => Some(*local_ip),
        }
    }

    fn external_ip(&self) -> Option<Ipv4Addr> {
        match self {
            Self::NatPmp { external_ip, .. }
            | Self::Pcp { external_ip, .. }
            | Self::Upnp { external_ip, .. } => *external_ip,
        }
    }

    fn mappings(&self) -> Vec<MappedPort> {
        match self {
            Self::NatPmp { mappings, .. } | Self::Upnp { mappings, .. } => mappings.clone(),
            Self::Pcp { leases, .. } => mappings_of(leases),
        }
    }

    fn set_refreshed(
        &mut self,
        external_ip: Option<Ipv4Addr>,
        mappings: Vec<MappedPort>,
        pcp_leases: Option<Vec<PcpLease>>,
    ) {
        match self {
            Self::NatPmp {
                external_ip: current_external,
                mappings: current_mappings,
                ..
            }
            | Self::Upnp {
                external_ip: current_external,
                mappings: current_mappings,
                ..
            } => {
                if external_ip.is_some() {
                    *current_external = external_ip;
                }
                *current_mappings = mappings;
            }
            Self::Pcp {
                external_ip: current_external,
                leases,
                ..
            } => {
                if external_ip.is_some() {
                    *current_external = external_ip;
                }
                if let Some(pcp_leases) = pcp_leases {
                    *leases = pcp_leases;
                } else {
                    *leases = mappings
                        .into_iter()
                        .map(|mapping| {
                            let nonce = leases
                                .iter()
                                .find(|(known, _)| {
                                    known.protocol == mapping.protocol
                                        && known.internal_port == mapping.internal_port
                                })
                                .map(|(_, nonce)| *nonce)
                                .unwrap_or([0u8; 12]);
                            (mapping, nonce)
                        })
                        .collect();
                }
            }
        }
    }

    fn renew(&self, requests: &[PortRequest], stop: &AtomicBool) -> Result<Renewal, String> {
        match self {
            Self::NatPmp {
                client,
                external_ip,
                ..
            } => {
                let (external, mappings) =
                    install_natpmp(client, *external_ip, requests, stop, false)?;
                Ok((external, mappings, None))
            }
            Self::Pcp {
                client, local_ip, ..
            } => {
                let (external, leases) = install_pcp(client, *local_ip, requests, stop, false)?;
                Ok((external, mappings_of(&leases), Some(leases)))
            }
            Self::Upnp {
                client, local_ip, ..
            } => {
                let (external, mappings) = install_upnp(client, *local_ip, requests, stop, false)?;
                Ok((external, mappings, None))
            }
        }
    }

    fn remove(&self, requests: &[PortRequest]) {
        match self {
            Self::NatPmp {
                client, mappings, ..
            } => {
                for mapping in mappings {
                    let _ = client.delete_port(
                        mapping.protocol,
                        mapping.internal_port,
                        mapping.external_port,
                    );
                }
                // Also try any requested port that was not recorded because a
                // previous refresh failed midway.
                for request in requests {
                    if !mappings.iter().any(|mapping| {
                        mapping.protocol == request.protocol
                            && mapping.internal_port == request.internal_port
                    }) {
                        let _ = client.delete_port(
                            request.protocol,
                            request.internal_port,
                            request.external_port,
                        );
                    }
                }
            }
            Self::Pcp { client, leases, .. } => {
                for (mapping, nonce) in leases {
                    let _ = client.delete_port(
                        mapping.protocol,
                        mapping.internal_port,
                        mapping.external_port,
                        *nonce,
                    );
                }
                for request in requests {
                    if !leases.iter().any(|(mapping, _)| {
                        mapping.protocol == request.protocol
                            && mapping.internal_port == request.internal_port
                    }) {
                        let _ = client.delete_port(
                            request.protocol,
                            request.internal_port,
                            request.external_port,
                            [0u8; 12],
                        );
                    }
                }
            }
            Self::Upnp {
                client, mappings, ..
            } => {
                for mapping in mappings {
                    let _ = client.delete_mapping(mapping.protocol, mapping.external_port);
                }
                for request in requests {
                    if !mappings.iter().any(|mapping| {
                        mapping.protocol == request.protocol
                            && mapping.internal_port == request.internal_port
                    }) {
                        let _ = client.delete_mapping(request.protocol, request.external_port);
                    }
                }
            }
        }
    }
}

fn install_natpmp(
    client: &NatPmpClient,
    current_external: Option<Ipv4Addr>,
    requests: &[PortRequest],
    stop: &AtomicBool,
    cleanup_on_error: bool,
) -> Result<(Option<Ipv4Addr>, Vec<MappedPort>), String> {
    let external = match client.external_address() {
        Ok(address) => Some(address.external_ip),
        Err(error) => {
            if current_external.is_some() {
                current_external
            } else {
                return Err(error);
            }
        }
    };
    if stop.load(Ordering::Relaxed) {
        return Err("stopped".to_string());
    }
    let mut mappings = Vec::new();
    for request in requests {
        if stop.load(Ordering::Relaxed) {
            if cleanup_on_error {
                delete_natpmp_mappings(client, &mappings);
            }
            return Err("stopped".to_string());
        }
        let external_port = if request.external_port == 0 {
            request.internal_port
        } else {
            request.external_port
        };
        match client.map_port(
            request.protocol,
            request.internal_port,
            external_port,
            REQUESTED_LEASE_SECS,
        ) {
            Ok(mapping) => mappings.push(MappedPort {
                protocol: request.protocol,
                internal_port: request.internal_port,
                external_port: mapping.external_port,
                description: request.description.clone(),
                lease_secs: mapping.lifetime_secs.max(1),
            }),
            Err(error) => {
                if cleanup_on_error {
                    delete_natpmp_mappings(client, &mappings);
                }
                return Err(format!(
                    "map {} {}: {error}",
                    request.protocol.as_str(),
                    request.internal_port
                ));
            }
        }
    }
    Ok((external, mappings))
}

fn delete_natpmp_mappings(client: &NatPmpClient, mappings: &[MappedPort]) {
    for mapping in mappings {
        let _ = client.delete_port(
            mapping.protocol,
            mapping.internal_port,
            mapping.external_port,
        );
    }
}

fn install_pcp(
    client: &PcpClient,
    _local_ip: Ipv4Addr,
    requests: &[PortRequest],
    stop: &AtomicBool,
    cleanup_on_error: bool,
) -> Result<(Option<Ipv4Addr>, Vec<PcpLease>), String> {
    let mut leases = Vec::new();
    let mut external = None;
    for request in requests {
        if stop.load(Ordering::Relaxed) {
            if cleanup_on_error {
                delete_pcp_leases(client, &leases);
            }
            return Err("stopped".to_string());
        }
        let suggested = if request.external_port == 0 {
            request.internal_port
        } else {
            request.external_port
        };
        match client.map_port(
            request.protocol,
            request.internal_port,
            suggested,
            REQUESTED_LEASE_SECS,
        ) {
            Ok(mapping) => {
                if mapping.external_ip != Ipv4Addr::UNSPECIFIED {
                    external = Some(mapping.external_ip);
                }
                leases.push((
                    MappedPort {
                        protocol: request.protocol,
                        internal_port: request.internal_port,
                        external_port: mapping.external_port,
                        description: request.description.clone(),
                        lease_secs: mapping.lifetime_secs.max(1),
                    },
                    mapping.nonce,
                ));
            }
            Err(error) => {
                if cleanup_on_error {
                    delete_pcp_leases(client, &leases);
                }
                return Err(format!(
                    "map {} {}: {error}",
                    request.protocol.as_str(),
                    request.internal_port
                ));
            }
        }
    }
    Ok((external, leases))
}

fn delete_pcp_leases(client: &PcpClient, leases: &[PcpLease]) {
    for (mapping, nonce) in leases {
        let _ = client.delete_port(
            mapping.protocol,
            mapping.internal_port,
            mapping.external_port,
            *nonce,
        );
    }
}

fn install_upnp(
    client: &UpnpGateway,
    local_ip: Ipv4Addr,
    requests: &[PortRequest],
    stop: &AtomicBool,
    cleanup_on_error: bool,
) -> Result<(Option<Ipv4Addr>, Vec<MappedPort>), String> {
    let mut mappings = Vec::new();
    for request in requests {
        if stop.load(Ordering::Relaxed) {
            if cleanup_on_error {
                delete_upnp_mappings(client, &mappings);
            }
            return Err("stopped".to_string());
        }
        let external_port = if request.external_port == 0 {
            request.internal_port
        } else {
            request.external_port
        };
        match client.add_mapping(request, local_ip, REQUESTED_LEASE_SECS) {
            Ok(()) => mappings.push(MappedPort {
                protocol: request.protocol,
                internal_port: request.internal_port,
                external_port,
                description: request.description.clone(),
                lease_secs: REQUESTED_LEASE_SECS,
            }),
            Err(error) => {
                if cleanup_on_error {
                    delete_upnp_mappings(client, &mappings);
                }
                return Err(format!(
                    "map {} {}: {error}",
                    request.protocol.as_str(),
                    request.internal_port
                ));
            }
        }
    }
    let external = client.external_address().ok();
    Ok((external, mappings))
}

fn delete_upnp_mappings(client: &UpnpGateway, mappings: &[MappedPort]) {
    for mapping in mappings {
        let _ = client.delete_mapping(mapping.protocol, mapping.external_port);
    }
}

fn renew_delay(mappings: &[MappedPort]) -> Duration {
    let lease = mappings
        .iter()
        .map(|mapping| mapping.lease_secs)
        .filter(|lease| *lease > 0)
        .min()
        .unwrap_or(REQUESTED_LEASE_SECS);
    let seconds = (lease / 2).clamp(1, 1800) as u64;
    Duration::from_secs(seconds)
}

fn establish(
    requests: &[PortRequest],
    stop: &AtomicBool,
    status: &Arc<Mutex<PortForwardStatus>>,
) -> Result<BackendSnapshot, String> {
    let gateway = route::default_gateway_ipv4();
    let local_ip = route::local_ipv4(gateway);
    {
        let mut guard = lock_status(status);
        guard.gateway = gateway;
        guard.local_ip = local_ip;
    }

    let mut errors = Vec::new();
    if let Some(gateway) = gateway {
        if stop.load(Ordering::Relaxed) {
            return Err("stopped".to_string());
        }
        let client = NatPmpClient::new(gateway);
        match install_natpmp(&client, None, requests, stop, true) {
            Ok((external_ip, mappings)) => {
                let renew_after = renew_delay(&mappings);
                return Ok(BackendSnapshot {
                    backend: Backend::NatPmp {
                        gateway,
                        client,
                        local_ip,
                        external_ip,
                        mappings,
                    },
                    renew_after,
                });
            }
            Err(error) => errors.push(format!("NAT-PMP: {error}")),
        }
    } else {
        errors.push("NAT-PMP: no default IPv4 gateway".to_string());
    }

    if stop.load(Ordering::Relaxed) {
        return Err("stopped".to_string());
    }
    if let (Some(gateway), Some(local_ip)) = (gateway, local_ip) {
        let client = PcpClient::new(gateway, local_ip);
        match install_pcp(&client, local_ip, requests, stop, true) {
            Ok((external_ip, leases)) => {
                let mappings = mappings_of(&leases);
                let renew_after = renew_delay(&mappings);
                return Ok(BackendSnapshot {
                    backend: Backend::Pcp {
                        gateway,
                        client,
                        local_ip,
                        external_ip,
                        leases,
                    },
                    renew_after,
                });
            }
            Err(error) => errors.push(format!("PCP: {error}")),
        }
    } else {
        errors.push("PCP: no default IPv4 gateway or local address".to_string());
    }

    if stop.load(Ordering::Relaxed) {
        return Err("stopped".to_string());
    }
    if let Some(local_ip) = local_ip {
        let discovery = UpnpGateway::discover(SSDP_TIMEOUT, stop);
        match discovery {
            Ok(client) => match install_upnp(&client, local_ip, requests, stop, true) {
                Ok((external_ip, mappings)) => {
                    let renew_after = renew_delay(&mappings);
                    return Ok(BackendSnapshot {
                        backend: Backend::Upnp {
                            gateway,
                            client,
                            local_ip,
                            external_ip,
                            mappings,
                        },
                        renew_after,
                    });
                }
                Err(error) => errors.push(format!("UPnP: {error}")),
            },
            Err(error) => errors.push(format!("UPnP: {error}")),
        }
    } else {
        errors.push("UPnP: no local IPv4 route".to_string());
    }
    Err(errors.join("; "))
}

fn lock_status(
    status: &Arc<Mutex<PortForwardStatus>>,
) -> std::sync::MutexGuard<'_, PortForwardStatus> {
    status
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn set_status_from_backend(status: &Arc<Mutex<PortForwardStatus>>, backend: &Backend) {
    let mut guard = lock_status(status);
    guard.running = true;
    guard.backend = Some(backend.backend_kind());
    guard.gateway = backend.gateway();
    guard.local_ip = backend.local_ip();
    guard.external_ip = backend.external_ip();
    guard.mappings = backend.mappings();
    guard.last_error = None;
}

fn run_worker(
    requests: Vec<PortRequest>,
    status: Arc<Mutex<PortForwardStatus>>,
    stop: Arc<AtomicBool>,
) {
    let mut backend: Option<Backend> = None;
    let mut next_renew: Option<Instant> = None;
    let mut next_attempt = Instant::now();

    loop {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let now = Instant::now();
        if backend.is_none() && now >= next_attempt {
            match establish(&requests, &stop, &status) {
                Ok(snapshot) => {
                    set_status_from_backend(&status, &snapshot.backend);
                    next_renew = Some(Instant::now() + snapshot.renew_after);
                    backend = Some(snapshot.backend);
                }
                Err(error) => {
                    let mut guard = lock_status(&status);
                    guard.running = true;
                    guard.backend = None;
                    guard.mappings.clear();
                    if error != "stopped" {
                        guard.last_error = Some(error);
                    }
                    drop(guard);
                    next_attempt = now + RETRY_DELAY;
                }
            }
        } else if let Some(deadline) = next_renew {
            if now >= deadline {
                if let Some(current) = backend.as_ref() {
                    match current.renew(&requests, &stop) {
                        Ok((external_ip, mappings, pcp_leases)) => {
                            if let Some(current) = backend.as_mut() {
                                current.set_refreshed(external_ip, mappings, pcp_leases);
                                let renew_after = renew_delay(&current.mappings());
                                set_status_from_backend(&status, current);
                                next_renew = Some(Instant::now() + renew_after);
                            }
                        }
                        Err(error) => {
                            if error == "stopped" {
                                break;
                            }
                            if let Some(current) = backend.take() {
                                current.remove(&requests);
                            }
                            {
                                let mut guard = lock_status(&status);
                                guard.backend = None;
                                guard.mappings.clear();
                                guard.external_ip = None;
                                guard.last_error = Some(format!("renew: {error}"));
                            }
                            next_renew = None;
                            next_attempt = Instant::now() + RETRY_DELAY;
                        }
                    }
                }
            }
        }
        thread::sleep(STOP_POLL);
    }

    if let Some(current) = backend {
        current.remove(&requests);
    }
    let mut guard = lock_status(&status);
    guard.running = false;
    guard.backend = None;
    guard.external_ip = None;
    guard.mappings.clear();
}

/// Background port-forwarding service.
pub struct PortForwardService {
    status: Arc<Mutex<PortForwardStatus>>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl PortForwardService {
    /// Starts discovery and mapping on a background thread. Fails the
    /// configuration only later through [`Self::status`].
    pub fn start(requests: Vec<PortRequest>) -> Self {
        let status = Arc::new(Mutex::new(PortForwardStatus {
            enabled: true,
            running: true,
            ..PortForwardStatus::default()
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let worker_status = Arc::clone(&status);
        let worker_stop = Arc::clone(&stop);
        let handle = thread::spawn(move || run_worker(requests, worker_status, worker_stop));
        Self {
            status,
            stop,
            handle: Some(handle),
        }
    }

    pub fn status(&self) -> PortForwardStatus {
        lock_status(&self.status).clone()
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for PortForwardService {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renew_delay_is_half_the_shortest_lease() {
        let mapping = |lease_secs| MappedPort {
            protocol: PortProtocol::Tcp,
            internal_port: 4662,
            external_port: 4662,
            description: "test".to_string(),
            lease_secs,
        };
        assert_eq!(
            renew_delay(&[mapping(3600), mapping(120)]),
            Duration::from_secs(60)
        );
        assert_eq!(renew_delay(&[mapping(10)]), Duration::from_secs(5));
        assert_eq!(renew_delay(&[]), Duration::from_secs(1800));
    }
}
