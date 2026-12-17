//! Real browser WASM Iroh 1.7 QUIC-over-relay networking layer for Decadence Rune.
//!
//! Provides non-blocking, `requestAnimationFrame`-friendly [`HostNet`] and [`ClientNet`]
//! handles built on [`iroh`] 1.7 (`presets::N0`) using:
//! - Length-prefixed (`u32` big-endian + UTF-8 JSON) framing over a persistent QUIC
//!   bidirectional stream per peer.
//! - Unreliable QUIC datagrams for high-frequency `ChannelProgress` / `ChannelingUpdate`
//!   telemetry when supported by the connection, falling back cleanly to the reliable
//!   bidirectional stream.
//! - Compact URL-safe Base64 join tickets encoding `EndpointId` + home `RelayUrl` for
//!   QR codes (`#join=<ticket>`).

pub mod framing;
mod quic_crypto;
pub mod ticket;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use bytes::Bytes;
use decadence_core::protocol::{ClientMsg, HostMsg};
use iroh::address_lookup::{PkarrPublisher, PkarrResolver};
use iroh::endpoint::{Builder as EndpointBuilder, Connection, presets};
use iroh::{Endpoint, RelayMap, RelayMode, RelayUrl, Watcher};
use tokio::sync::mpsc;

pub use crate::ticket::{encode_ticket, normalize_relay_url, parse_ticket};

/// Application-Layer Protocol Negotiation identifier for Decadence Rune.
pub const ALPN: &[u8] = b"decadence-rune/1";

/// Default n0 production relay URLs without trailing DNS root dots.
///
/// Iroh's built-in `RelayMode::Default` uses FQDN hostnames ending in `.`
/// (`euc1-1.relay.n0.iroh.link.`), which causes Safari / iOS WebKit TLS SNI
/// and WebSocket handshakes to fail or hang indefinitely.
const BROWSER_SAFE_N0_RELAYS: [&str; 4] = [
    "https://use1-1.relay.n0.iroh.link/",
    "https://usw1-1.relay.n0.iroh.link/",
    "https://euc1-1.relay.n0.iroh.link/",
    "https://aps1-1.relay.n0.iroh.link/",
];

fn browser_safe_n0_relay_map() -> RelayMap {
    RelayMap::from_iter(
        BROWSER_SAFE_N0_RELAYS
            .iter()
            .filter_map(|u| u.parse::<RelayUrl>().ok()),
    )
}

/// Configures an Iroh endpoint builder equivalent to `presets::N0` (Number 0 default
/// relay servers without trailing dots for Safari/WebKit compatibility + n0 Pkarr/DNS
/// address lookup), backed by the pure-Rust `rustls-rustcrypto` TLS provider so
/// `wasm32-unknown-unknown` builds cleanly with zero C/assembly dependencies.
fn n0_endpoint_builder() -> EndpointBuilder {
    let builder = Endpoint::builder(presets::Empty)
        .crypto_provider(quic_crypto::provider())
        .address_lookup(PkarrPublisher::n0_dns())
        .address_lookup(PkarrResolver::n0_dns())
        .relay_mode(RelayMode::Custom(browser_safe_n0_relay_map()));

    #[cfg(not(target_arch = "wasm32"))]
    let builder = builder.address_lookup(iroh::address_lookup::DnsAddressLookup::n0_dns());

    builder
}

#[cfg(target_arch = "wasm32")]
fn log_net(msg: &str) {
    web_sys::console::info_1(&wasm_bindgen::JsValue::from_str(msg));
}

#[cfg(not(target_arch = "wasm32"))]
fn log_net(_msg: &str) {}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
export function net_sleep_ms(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}
"#)]
extern "C" {
    fn net_sleep_ms(ms: u32) -> js_sys::Promise;
}

#[cfg(target_arch = "wasm32")]
async fn with_timeout<F, T>(ms: u32, label: &str, fut: F) -> Result<T, String>
where
    F: std::future::Future<Output = T>,
{
    use std::task::Poll;

    let mut fut = std::pin::pin!(fut);
    let mut timer = std::pin::pin!(wasm_bindgen_futures::JsFuture::from(net_sleep_ms(ms)));

    std::future::poll_fn(|cx| {
        if let Poll::Ready(val) = fut.as_mut().poll(cx) {
            return Poll::Ready(Ok(val));
        }
        if timer.as_mut().poll(cx).is_ready() {
            return Poll::Ready(Err(format!("{label} timed out after {}s", ms / 1000)));
        }
        Poll::Pending
    })
    .await
}

#[cfg(not(target_arch = "wasm32"))]
async fn with_timeout<F, T>(_ms: u32, _label: &str, fut: F) -> Result<T, String>
where
    F: std::future::Future<Output = T>,
{
    Ok(fut.await)
}

#[cfg(target_arch = "wasm32")]
fn spawn_task<F>(fut: F)
where
    F: std::future::Future<Output = ()> + 'static,
{
    wasm_bindgen_futures::spawn_local(fut);
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn_task<F>(fut: F)
where
    F: std::future::Future<Output = ()> + Send + 'static,
{
    tokio::spawn(fut);
}

struct PeerHandle {
    conn_gen: u64,
    conn: Connection,
    tx: mpsc::UnboundedSender<Vec<u8>>,
}

struct HostState {
    peers: HashMap<String, PeerHandle>,
    incoming: Vec<(String, ClientMsg)>,
    disconnected: Vec<String>,
}

impl HostState {
    fn new() -> Self {
        Self {
            peers: HashMap::new(),
            incoming: Vec::new(),
            disconnected: Vec::new(),
        }
    }
}

/// Host-side Iroh networking handle for the shared tabletop display.
pub struct HostNet {
    endpoint: Endpoint,
    state: Arc<Mutex<HostState>>,
}

impl HostNet {
    /// Binds an Iroh [`Endpoint`] (`presets::N0`), waits for [`Endpoint::online()`],
    /// and spawns the background peer accept loop.
    pub async fn start() -> Result<Self, String> {
        let endpoint = n0_endpoint_builder()
            .alpns(vec![ALPN.to_vec()])
            .bind()
            .await
            .map_err(|e| format!("failed to bind host iroh endpoint: {e}"))?;

        endpoint.online().await;

        let state = Arc::new(Mutex::new(HostState::new()));
        let accept_ep = endpoint.clone();
        let accept_state = Arc::clone(&state);

        spawn_task(async move {
            host_accept_loop(accept_ep, accept_state).await;
        });

        Ok(Self { endpoint, state })
    }

    /// Compact URL-safe ticket string encoding the host's [`iroh::EndpointAddr`]
    /// (`EndpointId` + home relay URL) for QR code `#join=<ticket>`.
    pub fn join_ticket(&self) -> String {
        let addr = self.endpoint.addr();
        encode_ticket(&addr)
    }

    /// Non-blocking drain of incoming `(peer_id, ClientMsg)` messages for the
    /// `requestAnimationFrame` loop.
    pub fn poll_incoming(&self) -> Vec<(String, ClientMsg)> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut guard.incoming)
    }

    /// Non-blocking drain of newly disconnected `peer_id` strings.
    pub fn poll_disconnected(&self) -> Vec<String> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut guard.disconnected)
    }

    /// Sends a [`HostMsg`] to a specific connected `peer_id`.
    ///
    /// High-frequency [`HostMsg::ChannelingUpdate`] messages attempt unreliable QUIC
    /// datagram delivery first and fall back transparently to the reliable bi-stream.
    pub fn send_to(&self, peer_id: &str, msg: &HostMsg) {
        let is_telemetry = matches!(msg, HostMsg::ChannelingUpdate(_));
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let Some(peer) = guard.peers.get(peer_id) else {
            return;
        };

        if is_telemetry && try_send_datagram(&peer.conn, msg) {
            return;
        }
        if let Ok(framed) = framing::encode_frame(msg) {
            let _ = peer.tx.send(framed);
        }
    }

    /// Broadcasts a [`HostMsg`] to all currently connected peers.
    pub fn broadcast(&self, msg: &HostMsg) {
        let is_telemetry = matches!(msg, HostMsg::ChannelingUpdate(_));
        let dgram_bytes = if is_telemetry {
            framing::encode_datagram(msg).ok()
        } else {
            None
        };
        let mut framed_cache: Option<Vec<u8>> = None;

        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        for peer in guard.peers.values() {
            if let Some(ref bytes) = dgram_bytes {
                if try_send_datagram_bytes(&peer.conn, bytes) {
                    continue;
                }
            }
            if framed_cache.is_none() {
                framed_cache = framing::encode_frame(msg).ok();
            }
            if let Some(ref framed) = framed_cache {
                let _ = peer.tx.send(framed.clone());
            }
        }
    }

    /// Returns the number of active connected peers.
    pub fn peer_count(&self) -> usize {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.peers.len()
    }
}

async fn host_accept_loop(endpoint: Endpoint, state: Arc<Mutex<HostState>>) {
    static NEXT_GEN: AtomicU64 = AtomicU64::new(1);

    while let Some(incoming) = endpoint.accept().await {
        let state = Arc::clone(&state);
        let conn_gen = NEXT_GEN.fetch_add(1, Ordering::Relaxed);

        spawn_task(async move {
            let conn = match incoming.await {
                Ok(c) => c,
                Err(err) => {
                    log_net(&format!("[HOST_NET] incoming handshake error: {err}"));
                    return;
                }
            };

            let peer_id = conn.remote_id().to_string();
            log_net(&format!("[HOST_NET] peer connected: {peer_id}"));

            let (mut send_stream, mut recv_stream) = match conn.accept_bi().await {
                Ok(streams) => streams,
                Err(err) => {
                    log_net(&format!("[HOST_NET] accept_bi error from {peer_id}: {err}"));
                    return;
                }
            };

            let (tx, mut rx) = mpsc::unbounded_channel::<Vec<u8>>();
            {
                let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
                guard.peers.insert(
                    peer_id.clone(),
                    PeerHandle {
                        conn_gen,
                        conn: conn.clone(),
                        tx,
                    },
                );
            }

            // Spawn reliable bi-stream writer for this peer.
            let writer_state = Arc::clone(&state);
            let writer_peer = peer_id.clone();
            spawn_task(async move {
                while let Some(framed) = rx.recv().await {
                    if framing::write_framed(&mut send_stream, &framed)
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
                let _ = send_stream.finish();
                remove_host_peer(&writer_state, &writer_peer, conn_gen);
            });

            // Spawn unreliable datagram reader for high-frequency telemetry (ChannelProgress).
            let dgram_conn = conn.clone();
            let dgram_state = Arc::clone(&state);
            let dgram_peer = peer_id.clone();
            spawn_task(async move {
                while let Ok(bytes) = dgram_conn.read_datagram().await {
                    if let Ok(msg) = framing::decode_datagram::<ClientMsg>(&bytes) {
                        let mut guard = dgram_state.lock().unwrap_or_else(|e| e.into_inner());
                        guard.incoming.push((dgram_peer.clone(), msg));
                    }
                }
            });

            // Drive reliable bi-stream reader until peer disconnects or errors.
            loop {
                match framing::read_frame::<ClientMsg>(&mut recv_stream).await {
                    Ok(Some(msg)) => {
                        let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
                        guard.incoming.push((peer_id.clone(), msg));
                    }
                    Ok(None) | Err(_) => break,
                }
            }

            remove_host_peer(&state, &peer_id, conn_gen);
        });
    }
}

fn remove_host_peer(state: &Arc<Mutex<HostState>>, peer_id: &str, conn_gen: u64) {
    let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
    let should_remove = guard
        .peers
        .get(peer_id)
        .is_some_and(|handle| handle.conn_gen == conn_gen);
    if should_remove {
        guard.peers.remove(peer_id);
        guard.disconnected.push(peer_id.to_string());
    }
}

struct ClientState {
    incoming: Vec<HostMsg>,
    status: String,
}

/// Phone-side Iroh networking handle connected to a [`HostNet`] tabletop display.
pub struct ClientNet {
    _endpoint: Endpoint,
    conn: Connection,
    tx: mpsc::UnboundedSender<Vec<u8>>,
    state: Arc<Mutex<ClientState>>,
    connected: Arc<AtomicBool>,
}

impl ClientNet {
    /// Parses a join ticket, binds an Iroh [`Endpoint`], waits for [`Endpoint::online()`],
    /// and connects to the Host using [`ALPN`].
    pub async fn connect(ticket: &str) -> Result<Self, String> {
        Self::connect_with_progress(ticket, |_| {}).await
    }

    /// Same as [`Self::connect`], reporting live handshake stages (`BINDING_IROH`,
    /// `CONNECTING_RELAY`, `DIALING_HOST`, `OPENING_STREAM`) and enforcing browser-safe
    /// timeouts so mobile Safari/WebKit never hangs silently.
    pub async fn connect_with_progress<F>(ticket: &str, mut on_stage: F) -> Result<Self, String>
    where
        F: FnMut(&str),
    {
        let host_addr = parse_ticket(ticket)?;
        let relays: Vec<RelayUrl> = host_addr
            .relay_urls()
            .map(normalize_relay_url)
            .collect();

        on_stage("BINDING_IROH");
        log_net(&format!(
            "[PHONE_NET] binding client endpoint (host_relays={})",
            relays.len()
        ));

        // When the ticket already includes the Host's relay URL(s), dial that exact relay
        // directly instead of probing all 4 global regions or publishing to Pkarr.
        let builder = if !relays.is_empty() {
            Endpoint::builder(presets::Empty)
                .crypto_provider(quic_crypto::provider())
                .relay_mode(RelayMode::Custom(RelayMap::from_iter(relays)))
        } else {
            n0_endpoint_builder()
        };

        let endpoint = builder
            .bind()
            .await
            .map_err(|e| format!("failed to bind client iroh endpoint: {e}"))?;

        on_stage("CONNECTING_RELAY");
        log_net("[PHONE_NET] waiting for relay WebSocket online...");
        if let Err(timeout_err) = with_timeout(12_000, "relay connect", endpoint.online()).await {
            let detail = endpoint
                .home_relay_status()
                .get()
                .into_iter()
                .filter_map(|st| {
                    st.last_error()
                        .map(|e| format!("{} ({e})", st.url()))
                })
                .collect::<Vec<_>>()
                .join("; ");
            let msg = if detail.is_empty() {
                timeout_err
            } else {
                format!("{timeout_err}: {detail}")
            };
            log_net(&format!("[PHONE_NET] relay online failed: {msg}"));
            return Err(msg);
        }

        on_stage("DIALING_HOST");
        log_net(&format!("[PHONE_NET] dialing host {}", host_addr.id));
        let conn = with_timeout(15_000, "host QUIC dial", endpoint.connect(host_addr, ALPN))
            .await?
            .map_err(|e| format!("failed to connect to host: {e}"))?;

        on_stage("OPENING_STREAM");
        log_net("[PHONE_NET] opening bidirectional stream...");
        let (mut send_stream, mut recv_stream) =
            with_timeout(8_000, "open bi-stream", conn.open_bi())
                .await?
                .map_err(|e| format!("failed to open bidirectional stream: {e}"))?;

        // Send a 0-length handshake frame so the host's `accept_bi()` wakes immediately.
        with_timeout(8_000, "stream handshake", framing::write_handshake(&mut send_stream))
            .await??;

        log_net("[PHONE_NET] stream open & handshake sent");

        let state = Arc::new(Mutex::new(ClientState {
            incoming: Vec::new(),
            status: "connected".to_string(),
        }));
        let connected = Arc::new(AtomicBool::new(true));
        let (tx, mut rx) = mpsc::unbounded_channel::<Vec<u8>>();

        // Spawn reliable bi-stream writer.
        let writer_state = Arc::clone(&state);
        let writer_connected = Arc::clone(&connected);
        spawn_task(async move {
            while let Some(framed) = rx.recv().await {
                if let Err(err) = framing::write_framed(&mut send_stream, &framed).await {
                    mark_client_disconnected(&writer_state, &writer_connected, &err);
                    break;
                }
            }
            let _ = send_stream.finish();
        });

        // Spawn unreliable datagram reader for high-frequency host broadcasts.
        let dgram_conn = conn.clone();
        let dgram_state = Arc::clone(&state);
        spawn_task(async move {
            while let Ok(bytes) = dgram_conn.read_datagram().await {
                if let Ok(msg) = framing::decode_datagram::<HostMsg>(&bytes) {
                    let mut guard = dgram_state.lock().unwrap_or_else(|e| e.into_inner());
                    guard.incoming.push(msg);
                }
            }
        });

        // Spawn reliable bi-stream reader.
        let reader_state = Arc::clone(&state);
        let reader_connected = Arc::clone(&connected);
        spawn_task(async move {
            loop {
                match framing::read_frame::<HostMsg>(&mut recv_stream).await {
                    Ok(Some(msg)) => {
                        let mut guard = reader_state.lock().unwrap_or_else(|e| e.into_inner());
                        guard.incoming.push(msg);
                    }
                    Ok(None) => {
                        mark_client_disconnected(&reader_state, &reader_connected, "host closed");
                        break;
                    }
                    Err(err) => {
                        mark_client_disconnected(&reader_state, &reader_connected, &err);
                        break;
                    }
                }
            }
        });

        Ok(Self {
            _endpoint: endpoint,
            conn,
            tx,
            state,
            connected,
        })
    }

    /// Non-blocking send of a [`ClientMsg`] to the Host.
    ///
    /// Uses unreliable QUIC datagrams for high-frequency [`ClientMsg::ChannelProgress`]
    /// telemetry when supported by the connection, falling back cleanly to the reliable
    /// bidirectional stream.
    pub fn send(&self, msg: &ClientMsg) {
        if !self.is_connected() {
            return;
        }
        if matches!(msg, ClientMsg::ChannelProgress { .. }) && try_send_datagram(&self.conn, msg) {
            return;
        }
        if let Ok(framed) = framing::encode_frame(msg) {
            let _ = self.tx.send(framed);
        }
    }

    /// Non-blocking drain of incoming [`HostMsg`] messages for the
    /// `requestAnimationFrame` loop.
    pub fn poll_incoming(&self) -> Vec<HostMsg> {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut guard.incoming)
    }

    /// Current connection status string (`"connected"`, `"disconnected: ..."`).
    pub fn status(&self) -> String {
        let guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.status.clone()
    }

    /// Returns `true` while the QUIC connection to the Host is active.
    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }
}

fn mark_client_disconnected(
    state: &Arc<Mutex<ClientState>>,
    connected: &Arc<AtomicBool>,
    reason: &str,
) {
    if connected.swap(false, Ordering::Relaxed) {
        let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
        guard.status = format!("disconnected: {reason}");
    }
}

fn try_send_datagram<T: serde::Serialize>(conn: &Connection, msg: &T) -> bool {
    let Ok(bytes) = framing::encode_datagram(msg) else {
        return false;
    };
    try_send_datagram_bytes(conn, &bytes)
}

fn try_send_datagram_bytes(conn: &Connection, bytes: &[u8]) -> bool {
    let Some(max_size) = conn.max_datagram_size() else {
        return false;
    };
    if bytes.len() > max_size {
        return false;
    }
    conn.send_datagram(Bytes::copy_from_slice(bytes)).is_ok()
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn pure_rust_quic_provider_builds_rustls_quic_configs() {
        let provider = quic_crypto::provider();
        let has_quic_initial = provider.cipher_suites.iter().any(|s| match s {
            rustls::SupportedCipherSuite::Tls13(t) => {
                t.common.suite == rustls::CipherSuite::TLS13_AES_128_GCM_SHA256 && t.quic.is_some()
            }
            _ => false,
        });
        assert!(
            has_quic_initial,
            "provider must expose TLS13_AES_128_GCM_SHA256 with QUIC support"
        );
    }

    #[tokio::test]
    #[ignore = "requires live UDP/network access outside sandbox"]
    async fn live_host_client_iroh_relay_round_trip() {
        let host = HostNet::start().await.expect("HostNet::start should succeed");
        let ticket = host.join_ticket();
        assert!(!ticket.is_empty());

        let client = ClientNet::connect(&ticket)
            .await
            .expect("ClientNet::connect should succeed");
        assert!(client.is_connected());

        client.send(&ClientMsg::Ping { seq: 77 });
        client.send(&ClientMsg::ChannelProgress {
            progress: 0.5,
            tilt_x: 0.1,
        });

        let mut got_ping = false;
        let mut peer_id = String::new();
        for _ in 0..50 {
            for (pid, msg) in host.poll_incoming() {
                if msg == (ClientMsg::Ping { seq: 77 }) {
                    got_ping = true;
                    peer_id = pid;
                }
            }
            if got_ping {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert!(got_ping, "host should receive Ping over real Iroh relay");

        host.send_to(&peer_id, &HostMsg::Pong { seq: 77 });
        let mut got_pong = false;
        for _ in 0..50 {
            for msg in client.poll_incoming() {
                if msg == (HostMsg::Pong { seq: 77 }) {
                    got_pong = true;
                }
            }
            if got_pong {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert!(got_pong, "client should receive Pong over real Iroh relay");
    }
}
