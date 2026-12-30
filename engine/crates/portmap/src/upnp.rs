//! Minimal UPnP IGD client: SSDP discovery, description parsing and
//! WANIPConnection/WANPPPConnection SOAP calls (AddPortMapping,
//! DeletePortMapping, GetExternalIPAddress).

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use quick_xml::events::Event;
use quick_xml::Reader;

use crate::{PortProtocol, PortRequest};

const SSDP_ADDRESS: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(239, 255, 255, 250), 1900);
const SSDP_IGD_V1: &str = "urn:schemas-upnp-org:device:InternetGatewayDevice:1";
const SSDP_IGD_V2: &str = "urn:schemas-upnp-org:device:InternetGatewayDevice:2";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
const IO_TIMEOUT: Duration = Duration::from_secs(4);
const MAX_HTTP_HEADER: usize = 64 * 1024;
const MAX_HTTP_BODY: usize = 512 * 1024;

/// Parsed `http://host[:port]/path` URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpUrl {
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl HttpUrl {
    pub fn parse(raw: &str) -> Option<Self> {
        let raw = raw.trim();
        let rest = strip_prefix_ignore_ascii_case(raw, "http://")?;
        let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let authority = &rest[..authority_end];
        let mut path = if authority_end < rest.len() {
            rest[authority_end..].to_string()
        } else {
            "/".to_string()
        };
        if let Some(fragment) = path.find('#') {
            path.truncate(fragment);
        }
        if path.is_empty() {
            path.push('/');
        } else if !path.starts_with('/') {
            path.insert(0, '/');
        }
        if authority.contains(['\r', '\n']) || path.contains(['\r', '\n']) {
            return None;
        }
        // Drop optional userinfo.
        let authority = authority.rsplit('@').next().unwrap_or(authority);
        let (host, port) = if let Some(after_bracket) = authority.strip_prefix('[') {
            let (host, remainder) = after_bracket.split_once(']')?;
            let port = match remainder.strip_prefix(':') {
                Some(port) => port.parse::<u16>().ok()?,
                None if remainder.is_empty() => 80,
                None => return None,
            };
            (host.to_string(), port)
        } else if let Some((host, port)) = authority.rsplit_once(':') {
            if host.contains(':') {
                return None;
            }
            (host.to_string(), port.parse::<u16>().ok()?)
        } else {
            (authority.to_string(), 80)
        };
        if host.is_empty() || port == 0 {
            return None;
        }
        Some(Self { host, port, path })
    }

    fn host_header(&self) -> String {
        let host = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        if self.port == 80 {
            host
        } else {
            format!("{host}:{}", self.port)
        }
    }
}

fn strip_prefix_ignore_ascii_case<'a>(value: &'a str, prefix: &str) -> Option<&'a str> {
    if value.len() < prefix.len() || !value[..prefix.len()].eq_ignore_ascii_case(prefix) {
        return None;
    }
    Some(&value[prefix.len()..])
}

fn normalize_path(raw: &str) -> String {
    let (path, query) = match raw.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (raw, None),
    };
    let trailing_slash = path.ends_with('/');
    let mut segments: Vec<&str> = Vec::new();
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            other => segments.push(other),
        }
    }
    let mut out = String::from("/");
    out.push_str(&segments.join("/"));
    if trailing_slash && !segments.is_empty() {
        out.push('/');
    }
    if let Some(query) = query {
        out.push('?');
        out.push_str(query);
    }
    out
}

fn resolve_url(base: &HttpUrl, reference: &str) -> Option<HttpUrl> {
    let reference = reference.trim();
    if reference.is_empty() {
        return Some(base.clone());
    }
    if strip_prefix_ignore_ascii_case(reference, "http://").is_some() {
        return HttpUrl::parse(reference);
    }
    if let Some(rest) = reference.strip_prefix("//") {
        return HttpUrl::parse(&format!("http://{rest}"));
    }
    let reference = match reference.find('#') {
        Some(index) => &reference[..index],
        None => reference,
    };
    if reference.starts_with('/') {
        return Some(HttpUrl {
            host: base.host.clone(),
            port: base.port,
            path: normalize_path(reference),
        });
    }
    let directory = match base.path.rfind('/') {
        Some(index) => &base.path[..=index],
        None => "/",
    };
    Some(HttpUrl {
        host: base.host.clone(),
        port: base.port,
        path: normalize_path(&format!("{directory}{reference}")),
    })
}

/// Extracts a single header value from an SSDP response.
fn ssdp_location(response: &str) -> Option<String> {
    for line in response.lines() {
        if let Some((name, value)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("location") {
                let value = value.trim();
                if !value.is_empty() {
                    return Some(value.to_string());
                }
            }
        }
    }
    None
}

fn ssdp_request(search_target: &str) -> String {
    format!(
        "M-SEARCH * HTTP/1.1\r\n\
         HOST: 239.255.255.250:1900\r\n\
         MAN: \"ssdp:discover\"\r\n\
         MX: 1\r\n\
         ST: {search_target}\r\n\r\n"
    )
}

/// A discovered gateway service (WANIPConnection or WANPPPConnection).
#[derive(Debug, Clone)]
pub struct UpnpGateway {
    location: HttpUrl,
    service_type: String,
    control_url: HttpUrl,
}

struct IgdDescription {
    service_type: String,
    control_url: String,
    url_base: Option<String>,
}

fn local_name(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).to_string()
}

fn resolve_reference(reference: &str) -> String {
    match reference {
        "amp" => "&".to_string(),
        "lt" => "<".to_string(),
        "gt" => ">".to_string(),
        "quot" => "\"".to_string(),
        "apos" => "'".to_string(),
        _ if reference.starts_with("#x") || reference.starts_with("#X") => {
            u32::from_str_radix(&reference[2..], 16)
                .ok()
                .and_then(char::from_u32)
                .map(String::from)
                .unwrap_or_else(|| format!("&{reference};"))
        }
        _ if reference.starts_with('#') => reference[1..]
            .parse::<u32>()
            .ok()
            .and_then(char::from_u32)
            .map(String::from)
            .unwrap_or_else(|| format!("&{reference};")),
        _ => format!("&{reference};"),
    }
}

fn parse_igd_description(xml: &str) -> Result<IgdDescription, String> {
    let mut reader = Reader::from_str(xml.trim_start_matches('\u{feff}'));
    reader.config_mut().trim_text(true);
    let mut stack: Vec<String> = Vec::new();
    let mut text = String::new();
    let mut url_base: Option<String> = None;
    let mut service_depth: Option<usize> = None;
    let mut service_type = String::new();
    let mut control_url = String::new();
    let mut services: Vec<(String, String)> = Vec::new();

    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                let name = local_name(element.name().as_ref());
                stack.push(name.clone());
                if name == "service" {
                    service_depth = Some(stack.len());
                    service_type.clear();
                    control_url.clear();
                }
                text.clear();
            }
            Ok(Event::Empty(_)) => {
                text.clear();
            }
            Ok(Event::Text(value)) => text.push_str(&value.xml10_content()),
            Ok(Event::CData(value)) => {
                text.push_str(value.as_ref());
            }
            Ok(Event::GeneralRef(reference)) => {
                let name = reference.into_inner();
                text.push_str(&resolve_reference(name.as_ref()));
            }
            Ok(Event::End(element)) => {
                let name = local_name(element.name().as_ref());
                let depth = stack.len();
                if service_depth.is_some() {
                    if name == "serviceType" {
                        service_type = text.trim().to_string();
                    } else if name == "controlURL" {
                        control_url = text.trim().to_string();
                    }
                } else if name == "URLBase" && !text.trim().is_empty() {
                    url_base = Some(text.trim().to_string());
                }
                text.clear();
                stack.pop();
                if name == "service" && service_depth == Some(depth) {
                    services.push((
                        std::mem::take(&mut service_type),
                        std::mem::take(&mut control_url),
                    ));
                    service_depth = None;
                }
            }
            Ok(Event::Eof) => break,
            Err(error) => return Err(format!("parse UPnP description: {error}")),
            _ => {}
        }
    }

    if services.is_empty() {
        return Err("no UPnP services in description".to_string());
    }
    let pick = |needle: &str| {
        services
            .iter()
            .find(|(service_type, control_url)| {
                service_type.contains(needle)
                    && !service_type.contains(['\r', '\n'])
                    && !control_url.is_empty()
            })
            .cloned()
    };
    let (service_type, control_url) = pick(":WANIPConnection:")
        .or_else(|| pick(":WANPPPConnection:"))
        .ok_or_else(|| "no WANIPConnection/WANPPPConnection service found".to_string())?;
    Ok(IgdDescription {
        service_type,
        control_url,
        url_base,
    })
}

fn xml_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

fn first_tag_text(xml: &str, tag: &str) -> Option<String> {
    let mut reader = Reader::from_str(xml.trim_start_matches('\u{feff}'));
    reader.config_mut().trim_text(true);
    let mut stack: Vec<String> = Vec::new();
    let mut capturing = 0usize;
    let mut text = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(element)) => {
                let name = local_name(element.name().as_ref());
                stack.push(name.clone());
                if name == tag && capturing == 0 {
                    capturing = stack.len();
                    text.clear();
                }
            }
            Ok(Event::Empty(element)) => {
                let name = local_name(element.name().as_ref());
                if name == tag && capturing == 0 {
                    return Some(String::new());
                }
            }
            Ok(Event::Text(value)) => {
                if capturing > 0 {
                    text.push_str(&value.xml10_content());
                }
            }
            Ok(Event::CData(value)) => {
                if capturing > 0 {
                    text.push_str(value.as_ref());
                }
            }
            Ok(Event::GeneralRef(reference)) => {
                if capturing > 0 {
                    let name = reference.into_inner();
                    text.push_str(&resolve_reference(name.as_ref()));
                }
            }
            Ok(Event::End(element)) => {
                let name = local_name(element.name().as_ref());
                let depth = stack.len();
                stack.pop();
                if capturing == depth {
                    let _ = name;
                    return Some(text.trim().to_string());
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => return None,
            _ => {}
        }
    }
    None
}

#[derive(Debug)]
struct HttpResponse {
    status: u16,
    body: Vec<u8>,
}

impl HttpResponse {
    fn body_text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

fn connect_tcp(url: &HttpUrl) -> Result<TcpStream, String> {
    let addresses: Vec<SocketAddr> = (url.host.as_str(), url.port)
        .to_socket_addrs()
        .map_err(|error| format!("resolve {}: {error}", url.host))?
        .collect();
    let mut last_error = format!("no addresses for {}", url.host);
    for address in addresses {
        match TcpStream::connect_timeout(&address, CONNECT_TIMEOUT) {
            Ok(stream) => return Ok(stream),
            Err(error) => last_error = error.to_string(),
        }
    }
    Err(format!("connect {}: {last_error}", url.host))
}

fn read_http_response(stream: &mut TcpStream) -> Result<HttpResponse, String> {
    stream
        .set_read_timeout(Some(IO_TIMEOUT))
        .map_err(|error| format!("disable UPnP read timeout: {error}"))?;
    let mut reader = BufReader::new(stream);
    let mut status_line = String::new();
    reader
        .read_line(&mut status_line)
        .map_err(|error| format!("read UPnP status: {error}"))?;
    let status = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|value| value.parse::<u16>().ok())
        .ok_or_else(|| format!("invalid UPnP HTTP status line: {}", status_line.trim()))?;
    let mut headers = HashMap::new();
    let mut header_bytes = status_line.len();
    loop {
        let mut line = String::new();
        let read = reader
            .read_line(&mut line)
            .map_err(|error| format!("read UPnP header: {error}"))?;
        if read == 0 {
            break;
        }
        header_bytes += read;
        if header_bytes > MAX_HTTP_HEADER {
            return Err("UPnP HTTP headers too large".to_string());
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((name, value)) = trimmed.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }

    let mut body = Vec::new();
    let chunked = headers
        .get("transfer-encoding")
        .is_some_and(|value| value.to_ascii_lowercase().contains("chunked"));
    if chunked {
        loop {
            let mut size_line = String::new();
            let read = reader
                .read_line(&mut size_line)
                .map_err(|error| format!("read UPnP chunk size: {error}"))?;
            if read == 0 {
                break;
            }
            let size_text = size_line.trim().split(';').next().unwrap_or("").trim();
            let size = usize::from_str_radix(size_text, 16)
                .map_err(|_| format!("invalid UPnP chunk size: {}", size_line.trim()))?;
            if size == 0 {
                let mut trailer = String::new();
                loop {
                    trailer.clear();
                    let read = reader
                        .read_line(&mut trailer)
                        .map_err(|error| format!("read UPnP trailer: {error}"))?;
                    if read == 0 || trailer.trim().is_empty() {
                        break;
                    }
                }
                break;
            }
            if body.len() + size > MAX_HTTP_BODY {
                return Err("UPnP HTTP body too large".to_string());
            }
            let mut chunk = vec![0u8; size];
            reader
                .read_exact(&mut chunk)
                .map_err(|error| format!("read UPnP chunk: {error}"))?;
            body.extend_from_slice(&chunk);
            let mut crlf = [0u8; 2];
            reader
                .read_exact(&mut crlf)
                .map_err(|error| format!("read UPnP chunk terminator: {error}"))?;
        }
    } else if let Some(length) = headers
        .get("content-length")
        .and_then(|value| value.parse::<usize>().ok())
    {
        if length > MAX_HTTP_BODY {
            return Err("UPnP HTTP body too large".to_string());
        }
        body.resize(length, 0);
        reader
            .read_exact(&mut body)
            .map_err(|error| format!("read UPnP body: {error}"))?;
    } else {
        let mut limit = reader.take((MAX_HTTP_BODY + 1) as u64);
        limit
            .read_to_end(&mut body)
            .map_err(|error| format!("read UPnP body: {error}"))?;
        if body.len() > MAX_HTTP_BODY {
            return Err("UPnP HTTP body too large".to_string());
        }
    }
    Ok(HttpResponse { status, body })
}

fn http_get(url: &HttpUrl) -> Result<HttpResponse, String> {
    let mut stream = connect_tcp(url)?;
    stream
        .set_write_timeout(Some(IO_TIMEOUT))
        .map_err(|error| format!("UPnP write timeout: {error}"))?;
    let request = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nAccept: text/xml, application/xml\r\n\r\n",
        url.path,
        url.host_header()
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|error| format!("write UPnP GET: {error}"))?;
    stream
        .flush()
        .map_err(|error| format!("flush UPnP GET: {error}"))?;
    read_http_response(&mut stream)
}

fn http_post_xml(url: &HttpUrl, soap_action: &str, body: &str) -> Result<HttpResponse, String> {
    let mut stream = connect_tcp(url)?;
    stream
        .set_write_timeout(Some(IO_TIMEOUT))
        .map_err(|error| format!("UPnP write timeout: {error}"))?;
    let request = format!(
        "POST {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nContent-Type: text/xml; charset=\"utf-8\"\r\nSOAPAction: \"{}\"\r\nContent-Length: {}\r\n\r\n{}",
        url.path,
        url.host_header(),
        soap_action,
        body.len(),
        body
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|error| format!("write UPnP POST: {error}"))?;
    stream
        .flush()
        .map_err(|error| format!("flush UPnP POST: {error}"))?;
    read_http_response(&mut stream)
}

impl UpnpGateway {
    /// Discovers an IGD, fetches its description and resolves the control URL.
    pub fn from_location(location: &str) -> Result<Self, String> {
        let location = HttpUrl::parse(location)
            .ok_or_else(|| format!("unsupported UPnP location: {location}"))?;
        let response = http_get(&location)?;
        if !(200..300).contains(&response.status) {
            return Err(format!("UPnP description HTTP {}", response.status));
        }
        let description = parse_igd_description(&response.body_text())?;
        let base = match description.url_base.as_deref() {
            Some(url_base) => resolve_url(&location, url_base)
                .ok_or_else(|| format!("invalid UPnP URLBase: {url_base}"))?,
            None => location.clone(),
        };
        let control_url = resolve_url(&base, &description.control_url)
            .ok_or_else(|| format!("invalid UPnP controlURL: {}", description.control_url))?;
        Ok(Self {
            location,
            service_type: description.service_type,
            control_url,
        })
    }

    /// Runs SSDP discovery and returns the first usable gateway.
    pub fn discover(timeout: Duration, stop: &AtomicBool) -> Result<Self, String> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
            .map_err(|error| format!("bind SSDP socket: {error}"))?;
        let mut send_error = None;
        for target in [SSDP_IGD_V1, SSDP_IGD_V2] {
            if let Err(error) = socket.send_to(ssdp_request(target).as_bytes(), SSDP_ADDRESS) {
                send_error = Some(format!("send SSDP: {error}"));
            }
        }
        let deadline = Instant::now() + timeout;
        let mut seen = HashSet::new();
        let mut last_error = send_error;
        let mut buffer = [0u8; 4096];
        while Instant::now() < deadline {
            if stop.load(Ordering::Relaxed) {
                return Err("stopped".to_string());
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            socket
                .set_read_timeout(Some(remaining.min(Duration::from_millis(200))))
                .map_err(|error| format!("SSDP timeout: {error}"))?;
            match socket.recv_from(&mut buffer) {
                Ok((len, _)) => {
                    let response = String::from_utf8_lossy(&buffer[..len]);
                    let Some(location) = ssdp_location(&response) else {
                        continue;
                    };
                    if !seen.insert(location.clone()) {
                        continue;
                    }
                    match Self::from_location(&location) {
                        Ok(gateway) => return Ok(gateway),
                        Err(error) => last_error = Some(error),
                    }
                }
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) => {}
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) => return Err(format!("SSDP receive: {error}")),
            }
        }
        Err(last_error.unwrap_or_else(|| "no UPnP IGD responded".to_string()))
    }

    pub fn location(&self) -> &HttpUrl {
        &self.location
    }

    pub fn control_url(&self) -> &HttpUrl {
        &self.control_url
    }

    pub fn service_type(&self) -> &str {
        &self.service_type
    }

    fn soap_call(&self, action: &str, arguments: &str) -> Result<HttpResponse, String> {
        let envelope = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
             <s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\">\
             <s:Body><u:{action} xmlns:u=\"{}\">{arguments}</u:{action}></s:Body></s:Envelope>",
            self.service_type
        );
        let soap_action = format!("{}#{action}", self.service_type);
        http_post_xml(&self.control_url, &soap_action, &envelope)
    }

    fn soap_result(response: &HttpResponse, action: &str) -> Result<String, String> {
        let body = response.body_text();
        if (200..300).contains(&response.status) {
            return Ok(body);
        }
        let code = first_tag_text(&body, "errorCode");
        let description = first_tag_text(&body, "errorDescription");
        let detail = match (code.as_deref(), description.as_deref()) {
            (Some(code), Some(description)) => format!(" (UPnP {code}: {description})"),
            (Some(code), None) => format!(" (UPnP {code})"),
            (None, Some(description)) => format!(" ({description})"),
            (None, None) => String::new(),
        };
        Err(format!("UPnP {action} HTTP {}{detail}", response.status))
    }

    fn error_is_conflict(response: &HttpResponse) -> bool {
        if (200..300).contains(&response.status) {
            return false;
        }
        first_tag_text(&response.body_text(), "errorCode").as_deref() == Some("718")
    }

    /// Adds (or renews) a mapping for `request` pointing at `local_ip`.
    pub fn add_mapping(
        &self,
        request: &PortRequest,
        local_ip: Ipv4Addr,
        lease_secs: u32,
    ) -> Result<(), String> {
        let external_port = if request.external_port == 0 {
            request.internal_port
        } else {
            request.external_port
        };
        let arguments = format!(
            "<NewRemoteHost></NewRemoteHost>\
             <NewExternalPort>{external_port}</NewExternalPort>\
             <NewProtocol>{}</NewProtocol>\
             <NewInternalPort>{}</NewInternalPort>\
             <NewInternalClient>{}</NewInternalClient>\
             <NewEnabled>1</NewEnabled>\
             <NewPortMappingDescription>{}</NewPortMappingDescription>\
             <NewLeaseDuration>{lease_secs}</NewLeaseDuration>",
            request.protocol.as_upnp(),
            request.internal_port,
            local_ip,
            xml_escape(&request.description)
        );
        let response = self.soap_call("AddPortMapping", &arguments)?;
        if (200..300).contains(&response.status) {
            return Ok(());
        }
        if Self::error_is_conflict(&response) {
            // Some routers report 718 when an identical stale mapping already
            // exists; remove it and retry once.
            let _ = self.delete_mapping(request.protocol, external_port);
            let retry = self.soap_call("AddPortMapping", &arguments)?;
            Self::soap_result(&retry, "AddPortMapping")?;
            return Ok(());
        }
        Self::soap_result(&response, "AddPortMapping").map(|_| ())
    }

    pub fn delete_mapping(&self, protocol: PortProtocol, external_port: u16) -> Result<(), String> {
        let arguments = format!(
            "<NewRemoteHost></NewRemoteHost>\
             <NewExternalPort>{external_port}</NewExternalPort>\
             <NewProtocol>{}</NewProtocol>",
            protocol.as_upnp()
        );
        let response = self.soap_call("DeletePortMapping", &arguments)?;
        Self::soap_result(&response, "DeletePortMapping").map(|_| ())
    }

    pub fn external_address(&self) -> Result<Ipv4Addr, String> {
        let response = self.soap_call("GetExternalIPAddress", "")?;
        let body = Self::soap_result(&response, "GetExternalIPAddress")?;
        let value = first_tag_text(&body, "NewExternalIPAddress")
            .ok_or_else(|| "UPnP response has no external address".to_string())?;
        value
            .parse::<Ipv4Addr>()
            .map_err(|_| format!("invalid UPnP external address: {value}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    const DESCRIPTION: &str = r#"<?xml version="1.0"?>
<root xmlns="urn:schemas-upnp-org:device-1-0">
  <device>
    <deviceType>urn:schemas-upnp-org:device:InternetGatewayDevice:1</deviceType>
    <deviceList><device>
      <deviceType>urn:schemas-upnp-org:device:WANDevice:1</deviceType>
      <deviceList><device>
        <deviceType>urn:schemas-upnp-org:device:WANConnectionDevice:1</deviceType>
        <serviceList>
          <service>
            <serviceType>urn:schemas-upnp-org:service:WANPPPConnection:1</serviceType>
            <controlURL>/ppp/control</controlURL>
          </service>
          <service>
            <serviceType>urn:schemas-upnp-org:service:WANIPConnection:1</serviceType>
            <controlURL>ctl/IPConn</controlURL>
          </service>
        </serviceList>
      </device></deviceList>
    </device></deviceList>
  </device>
</root>"#;

    const DESCRIPTION_WITH_URLBASE: &str = r#"<?xml version="1.0"?>
<root xmlns="urn:schemas-upnp-org:device-1-0">
  <URLBase>http://10.0.0.1:5000/root/</URLBase>
  <device><serviceList><service>
    <serviceType>urn:schemas-upnp-org:service:WANIPConnection:1</serviceType>
    <controlURL>ctl/IPConn</controlURL>
  </service></serviceList></device>
</root>"#;

    fn mock_http(responses: Vec<(u16, String)>) -> (String, thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let mut requests = Vec::new();
            for (status, body) in responses {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut request = String::new();
                let mut content_length = 0usize;
                loop {
                    let mut line = String::new();
                    let read = reader.read_line(&mut line).unwrap();
                    if read == 0 {
                        break;
                    }
                    request.push_str(&line);
                    if let Some((name, value)) = line.split_once(':') {
                        if name.eq_ignore_ascii_case("content-length") {
                            content_length = value.trim().parse().unwrap();
                        }
                    }
                    if line == "\r\n" || line == "\n" {
                        break;
                    }
                }
                let mut body_bytes = vec![0u8; content_length];
                reader.read_exact(&mut body_bytes).unwrap();
                request.push_str(&String::from_utf8_lossy(&body_bytes));
                requests.push(request);
                write!(
                    stream,
                    "HTTP/1.1 {status} OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
            requests
        });
        (format!("http://{address}/desc.xml"), handle)
    }

    #[test]
    fn parses_description_and_prefers_wanipconnection() {
        let description = parse_igd_description(DESCRIPTION).unwrap();
        assert_eq!(
            description.service_type,
            "urn:schemas-upnp-org:service:WANIPConnection:1"
        );
        assert_eq!(description.control_url, "ctl/IPConn");
        assert_eq!(description.url_base, None);
        let with_base = parse_igd_description(DESCRIPTION_WITH_URLBASE).unwrap();
        assert_eq!(
            with_base.url_base.as_deref(),
            Some("http://10.0.0.1:5000/root/")
        );
    }

    #[test]
    fn resolves_relative_and_absolute_urls() {
        let base = HttpUrl::parse("http://192.168.1.1:5000/root/desc.xml").unwrap();
        assert_eq!(
            resolve_url(&base, "ctl/IPConn").unwrap().path,
            "/root/ctl/IPConn"
        );
        assert_eq!(
            resolve_url(&base, "/ctl/IPConn").unwrap().path,
            "/ctl/IPConn"
        );
        assert_eq!(
            resolve_url(&base, "http://10.0.0.2:1234/x").unwrap(),
            HttpUrl::parse("http://10.0.0.2:1234/x").unwrap()
        );
        assert_eq!(resolve_url(&base, "../ctl?x=1").unwrap().path, "/ctl?x=1");
    }

    #[test]
    fn parses_ssdp_location_and_requests() {
        let response = "HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age=120\r\nLocation: http://192.168.1.1:5000/rootDesc.xml\r\nST: upnp:rootdevice\r\n\r\n";
        assert_eq!(
            ssdp_location(response).as_deref(),
            Some("http://192.168.1.1:5000/rootDesc.xml")
        );
        let request = ssdp_request(SSDP_IGD_V1);
        assert!(request.contains("ST: urn:schemas-upnp-org:device:InternetGatewayDevice:1"));
        assert!(request.contains("MAN: \"ssdp:discover\""));
    }

    #[test]
    fn gateway_adds_deletes_and_reads_external_address() {
        let add_ok = "<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\"><s:Body><u:AddPortMappingResponse xmlns:u=\"urn:schemas-upnp-org:service:WANIPConnection:1\"/></s:Body></s:Envelope>".to_string();
        let ext_ok = "<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\"><s:Body><u:GetExternalIPAddressResponse><NewExternalIPAddress>203.0.113.5</NewExternalIPAddress></u:GetExternalIPAddressResponse></s:Body></s:Envelope>".to_string();
        let del_ok =
            "<s:Envelope><s:Body><u:DeletePortMappingResponse/></s:Body></s:Envelope>".to_string();
        let (location, handle) = mock_http(vec![
            (200, DESCRIPTION.to_string()),
            (200, add_ok),
            (200, ext_ok),
            (200, del_ok),
        ]);
        let gateway = UpnpGateway::from_location(&location).unwrap();
        assert_eq!(gateway.control_url().host, "127.0.0.1");
        assert_eq!(gateway.control_url().path, "/ctl/IPConn");
        let request = PortRequest::new(PortProtocol::Tcp, 4662, "lphant-ed2k");
        gateway
            .add_mapping(&request, Ipv4Addr::new(192, 168, 1, 10), 3600)
            .unwrap();
        assert_eq!(
            gateway.external_address().unwrap(),
            Ipv4Addr::new(203, 0, 113, 5)
        );
        gateway.delete_mapping(PortProtocol::Tcp, 4662).unwrap();
        let requests = handle.join().unwrap();
        assert_eq!(requests.len(), 4);
        assert!(requests[0].starts_with("GET /desc.xml HTTP/1.1"));
        assert!(requests[1].contains("POST /ctl/IPConn HTTP/1.1"));
        assert!(requests[1].contains(
            "SOAPAction: \"urn:schemas-upnp-org:service:WANIPConnection:1#AddPortMapping\""
        ));
        assert!(requests[1].contains("<NewExternalPort>4662</NewExternalPort>"));
        assert!(requests[1].contains("<NewInternalClient>192.168.1.10</NewInternalClient>"));
        assert!(requests[1]
            .contains("<NewPortMappingDescription>lphant-ed2k</NewPortMappingDescription>"));
        assert!(requests[2].contains("#GetExternalIPAddress"));
        assert!(requests[3].contains("#DeletePortMapping"));
    }

    #[test]
    fn add_mapping_retries_after_conflict_718() {
        let fault = "<s:Envelope><s:Body><s:Fault><detail><UPnPError><errorCode>718</errorCode><errorDescription>ConflictInMappingEntry</errorDescription></UPnPError></detail></s:Fault></s:Body></s:Envelope>".to_string();
        let del_ok =
            "<s:Envelope><s:Body><u:DeletePortMappingResponse/></s:Body></s:Envelope>".to_string();
        let add_ok =
            "<s:Envelope><s:Body><u:AddPortMappingResponse/></s:Body></s:Envelope>".to_string();
        let (location, handle) = mock_http(vec![
            (200, DESCRIPTION.to_string()),
            (500, fault),
            (200, del_ok),
            (200, add_ok),
        ]);
        let gateway = UpnpGateway::from_location(&location).unwrap();
        let request = PortRequest::new(PortProtocol::Udp, 4672, "lphant-ed2k-udp");
        gateway
            .add_mapping(&request, Ipv4Addr::new(192, 168, 1, 10), 3600)
            .unwrap();
        let requests = handle.join().unwrap();
        assert_eq!(requests.len(), 4);
        assert!(requests[2].contains("#DeletePortMapping"));
        assert!(requests[3].contains("#AddPortMapping"));
    }

    #[test]
    fn parses_chunked_http_response() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .write_all(
                    b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n5\r\n<foo>\r\n3\r\nbar\r\n0\r\n\r\n",
                )
                .unwrap();
        });
        let response = read_http_response(&mut TcpStream::connect(address).unwrap()).unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(response.body_text(), "<foo>bar");
        handle.join().unwrap();
    }
}
