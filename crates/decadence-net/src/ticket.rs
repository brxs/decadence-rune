//! Compact, URL-safe join ticket encoding for an Iroh [`EndpointAddr`].
//!
//! Binary layout (version `0x01`):
//! - `1 byte`: format version (`0x01`)
//! - `32 bytes`: raw Ed25519 [`EndpointId`] public key
//! - `1 byte`: number of relay URLs (`N`, usually `1`)
//! - repeated `N` times:
//!   - `2 bytes` big-endian `u16`: UTF-8 byte length of relay URL
//!   - `len bytes`: UTF-8 relay URL string
//!
//! The binary payload is encoded with URL-safe Base64 without padding (`A-Z`, `a-z`, `0-9`, `-`, `_`),
//! keeping QR codes short (~100 chars) and safe for URL hash fragments (`#join=<ticket>`).

use iroh::{EndpointAddr, EndpointId, RelayUrl, TransportAddr};

const TICKET_VERSION: u8 = 0x01;
const ENDPOINT_ID_LEN: usize = 32;

/// Strips any trailing DNS root dot from a [`RelayUrl`]'s hostname
/// (e.g. `https://euc1-1.relay.n0.iroh.link./` -> `https://euc1-1.relay.n0.iroh.link/`).
///
/// Safari / iOS WebKit fails TLS SNI & WebSocket handshakes when hostnames end with `.`.
pub fn normalize_relay_url(url: &RelayUrl) -> RelayUrl {
    let raw = url.as_str();
    let Some(scheme_end) = raw.find("://") else {
        return url.clone();
    };
    let after_scheme = scheme_end + 3;
    let host_end = raw[after_scheme..]
        .find(['/', '?', '#', ':'])
        .map(|i| after_scheme + i)
        .unwrap_or(raw.len());
    let host = &raw[after_scheme..host_end];
    if let Some(trimmed) = host.strip_suffix('.') {
        let mut normalized = String::with_capacity(raw.len());
        normalized.push_str(&raw[..after_scheme]);
        normalized.push_str(trimmed);
        normalized.push_str(&raw[host_end..]);
        if let Ok(parsed) = normalized.parse::<RelayUrl>() {
            return parsed;
        }
    }
    url.clone()
}

/// Encodes an [`EndpointAddr`] into a compact URL-safe ticket string.
///
/// Only the endpoint's [`EndpointId`] and its normalized relay URL(s) are included, keeping QR codes
/// crisp and scannable for browser WASM relay-mode connections.
pub fn encode_ticket(addr: &EndpointAddr) -> String {
    let relays: Vec<RelayUrl> = addr.relay_urls().map(normalize_relay_url).collect();
    let relay_count = relays.len().min(u8::MAX as usize);

    let mut buf = Vec::with_capacity(1 + ENDPOINT_ID_LEN + 1 + 48);
    buf.push(TICKET_VERSION);
    buf.extend_from_slice(addr.id.as_bytes());
    buf.push(relay_count as u8);

    for relay in relays.into_iter().take(relay_count) {
        let bytes = relay.as_str().as_bytes();
        let len = bytes.len().min(u16::MAX as usize) as u16;
        buf.extend_from_slice(&len.to_be_bytes());
        buf.extend_from_slice(&bytes[..len as usize]);
    }

    base64url_encode(&buf)
}

/// Parses a compact URL-safe join ticket into an [`EndpointAddr`].
///
/// Accepts either:
/// - A ticket produced by [`encode_ticket`] (optionally prefixed with `#join=` or `join=`), or
/// - A raw 64-character hex [`EndpointId`] string (which resolves via n0 Pkarr/DNS).
pub fn parse_ticket(ticket: &str) -> Result<EndpointAddr, String> {
    let trimmed = ticket.trim();
    let raw = trimmed
        .strip_prefix("#join=")
        .or_else(|| trimmed.strip_prefix("join="))
        .unwrap_or(trimmed);

    if raw.is_empty() {
        return Err("join ticket is empty".to_string());
    }

    // Fallback: allow pasting a raw EndpointId directly.
    if raw.len() == 64 && raw.bytes().all(|b| b.is_ascii_hexdigit()) {
        if let Ok(id) = raw.parse::<EndpointId>() {
            return Ok(EndpointAddr::new(id));
        }
    }

    let bytes = base64url_decode(raw)?;
    if bytes.len() < 1 + ENDPOINT_ID_LEN + 1 {
        return Err("join ticket is too short".to_string());
    }

    let version = bytes[0];
    if version != TICKET_VERSION {
        return Err(format!("unsupported join ticket version: {version}"));
    }

    let id_bytes: [u8; ENDPOINT_ID_LEN] = bytes[1..1 + ENDPOINT_ID_LEN]
        .try_into()
        .map_err(|_| "invalid endpoint id length in ticket".to_string())?;
    let id = EndpointId::from_bytes(&id_bytes)
        .map_err(|e| format!("invalid endpoint id in ticket: {e}"))?;

    let relay_count = bytes[1 + ENDPOINT_ID_LEN] as usize;
    let mut cursor = 1 + ENDPOINT_ID_LEN + 1;
    let mut addrs = Vec::with_capacity(relay_count);

    for _ in 0..relay_count {
        if cursor + 2 > bytes.len() {
            return Err("truncated relay URL length in ticket".to_string());
        }
        let len = u16::from_be_bytes([bytes[cursor], bytes[cursor + 1]]) as usize;
        cursor += 2;
        if cursor + len > bytes.len() {
            return Err("truncated relay URL bytes in ticket".to_string());
        }
        let url_str = std::str::from_utf8(&bytes[cursor..cursor + len])
            .map_err(|e| format!("invalid UTF-8 relay URL in ticket: {e}"))?;
        cursor += len;
        let relay_url: RelayUrl = url_str
            .parse()
            .map_err(|e| format!("invalid relay URL '{url_str}' in ticket: {e}"))?;
        addrs.push(TransportAddr::Relay(normalize_relay_url(&relay_url)));
    }

    Ok(EndpointAddr::from_parts(id, addrs))
}

const B64URL_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn base64url_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let mut chunks = input.chunks_exact(3);

    for chunk in &mut chunks {
        let n = ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8) | (chunk[2] as u32);
        out.push(B64URL_ALPHABET[((n >> 18) & 0x3f) as usize] as char);
        out.push(B64URL_ALPHABET[((n >> 12) & 0x3f) as usize] as char);
        out.push(B64URL_ALPHABET[((n >> 6) & 0x3f) as usize] as char);
        out.push(B64URL_ALPHABET[(n & 0x3f) as usize] as char);
    }

    let rem = chunks.remainder();
    match rem.len() {
        1 => {
            let n = (rem[0] as u32) << 16;
            out.push(B64URL_ALPHABET[((n >> 18) & 0x3f) as usize] as char);
            out.push(B64URL_ALPHABET[((n >> 12) & 0x3f) as usize] as char);
        }
        2 => {
            let n = ((rem[0] as u32) << 16) | ((rem[1] as u32) << 8);
            out.push(B64URL_ALPHABET[((n >> 18) & 0x3f) as usize] as char);
            out.push(B64URL_ALPHABET[((n >> 12) & 0x3f) as usize] as char);
            out.push(B64URL_ALPHABET[((n >> 6) & 0x3f) as usize] as char);
        }
        _ => {}
    }

    out
}

fn base64url_decode(input: &str) -> Result<Vec<u8>, String> {
    let cleaned = input.trim_end_matches('=');
    let mut out = Vec::with_capacity((cleaned.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;

    for b in cleaned.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return Err(format!("invalid base64url character: '{}'", b as char)),
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1u32 << bits) - 1;
        }
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use iroh::SecretKey;

    #[test]
    fn ticket_round_trip_with_relay() {
        let key = SecretKey::from_bytes(&[7u8; 32]);
        let relay: RelayUrl = "https://use1-1.relay.iroh.network./".parse().unwrap();
        let addr = EndpointAddr::new(key.public()).with_relay_url(relay.clone());

        let ticket = encode_ticket(&addr);
        assert!(
            ticket.len() < 120,
            "ticket should stay compact for QR codes, got {} chars: {ticket}",
            ticket.len()
        );
        assert!(
            ticket
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'),
            "ticket must be URL-safe"
        );

        let parsed = parse_ticket(&ticket).expect("parse_ticket should succeed");
        assert_eq!(parsed.id, addr.id);
        let expected_relay: RelayUrl = "https://use1-1.relay.iroh.network/".parse().unwrap();
        let parsed_relays: Vec<&RelayUrl> = parsed.relay_urls().collect();
        assert_eq!(parsed_relays, vec![&expected_relay]);

        // Also accept `#join=` prefix.
        let prefixed = format!("#join={ticket}");
        let parsed_prefixed = parse_ticket(&prefixed).expect("prefixed ticket should parse");
        assert_eq!(parsed_prefixed, parsed);
    }

    #[test]
    fn ticket_accepts_raw_endpoint_id() {
        let key = SecretKey::from_bytes(&[42u8; 32]);
        let raw_id = key.public().to_string();
        let parsed = parse_ticket(&raw_id).expect("raw EndpointId should parse");
        assert_eq!(parsed.id, key.public());
        assert!(parsed.is_empty());
    }
}
