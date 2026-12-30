//! Linux route-table helpers for discovering the IPv4 default gateway and
//! local source address.

use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};

/// Reads the IPv4 default gateway from `/proc/net/route`.
pub fn default_gateway_ipv4() -> Option<Ipv4Addr> {
    let table = std::fs::read_to_string("/proc/net/route").ok()?;
    parse_default_gateway(&table)
}

/// Parses `/proc/net/route` and returns the lowest-metric default gateway.
pub fn parse_default_gateway(table: &str) -> Option<Ipv4Addr> {
    let mut best: Option<(u32, Ipv4Addr)> = None;
    for line in table.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 8 {
            continue;
        }
        let Ok(destination) = u32::from_str_radix(fields[1], 16) else {
            continue;
        };
        let Ok(gateway) = u32::from_str_radix(fields[2], 16) else {
            continue;
        };
        let Ok(flags) = u32::from_str_radix(fields[3], 16) else {
            continue;
        };
        let Ok(metric) = fields[6].parse::<u32>() else {
            continue;
        };
        let Ok(mask) = u32::from_str_radix(fields[7], 16) else {
            continue;
        };
        if destination != 0 || mask != 0 || gateway == 0 || flags & 0x1 == 0 {
            continue;
        }
        // `/proc/net/route` stores addresses in host byte order.
        let gateway = Ipv4Addr::from(gateway.to_ne_bytes());
        if best.is_none_or(|(best_metric, _)| metric < best_metric) {
            best = Some((metric, gateway));
        }
    }
    best.map(|(_, gateway)| gateway)
}

/// Finds the local IPv4 address used to reach `remote` without sending
/// packets (UDP `connect` only selects a route).
pub fn local_ipv4_for(remote: Ipv4Addr) -> Option<Ipv4Addr> {
    if remote.is_unspecified() {
        return None;
    }
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect(SocketAddrV4::new(remote, 9)).ok()?;
    match socket.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

/// Best-effort local IPv4 for the default route, falling back to the route
/// toward a public address when `/proc/net/route` is unavailable.
pub fn local_ipv4(gateway: Option<Ipv4Addr>) -> Option<Ipv4Addr> {
    gateway
        .and_then(local_ipv4_for)
        .or_else(|| local_ipv4_for(Ipv4Addr::new(8, 8, 8, 8)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lowest_metric_default_gateway() {
        let table = "\
Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT
eth0\t0000A8C0\t00000000\t0001\t0\t0\t0\t00FFFFFF\t0\t0\t0
wlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0
eth0\t00000000\t0102A8C0\t0003\t0\t0\t100\t00000000\t0\t0\t0
";
        assert_eq!(
            parse_default_gateway(table),
            Some(Ipv4Addr::new(192, 168, 2, 1))
        );
    }

    #[test]
    fn ignores_non_default_and_down_routes() {
        let table = "\
Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT
eth0\t0000A8C0\t00000000\t0001\t0\t0\t0\t00FFFFFF\t0\t0\t0
eth0\t00000000\t0101A8C0\t0000\t0\t0\t0\t00000000\t0\t0\t0
";
        assert_eq!(parse_default_gateway(table), None);
    }
}
