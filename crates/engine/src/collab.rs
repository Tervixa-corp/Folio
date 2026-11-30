//! Pure-Rust local-first LAN WebSocket real-time co-authoring & presence engine.
//!
//! Runs directly inside Folio with zero cloud dependency or external server:
//! - One author clicks **Host Session** (`collab.host`) to start an embedded RFC 6455 WebSocket
//!   server bound to the local network (with optional room passcode).
//! - Teammates on the same Wi-Fi/LAN join (`collab.join`) with the displayed `ws://...` URL.
//! - Late joiners immediately sync the live document snapshot, subsequent edits propagate in
//!   real time with echo suppression and safe command filtering, and live peer carets/presence
//!   appear in Folio's Co-Authoring dialog and status bar.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[cfg(not(target_arch = "wasm32"))]
use crate::doc_state::Selection;

/// Maximum WebSocket payload frame size accepted (16 MiB).
#[cfg(not(target_arch = "wasm32"))]
const MAX_FRAME_BYTES: usize = 16 * 1024 * 1024;

/// RFC 6455 §1.3 globally unique WebSocket handshake GUID.
#[cfg(any(test, not(target_arch = "wasm32")))]
const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// Distinct, accessible peer badge colors cycled across connected authors.
#[cfg(not(target_arch = "wasm32"))]
const PEER_COLORS: &[&str] = &["#156082", "#C04F15", "#196B24", "#7030A0", "#0F9ED5", "#A02B93"];

/// Role of the local session in a live co-authoring room.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CollabRole {
    #[default]
    Offline,
    Host,
    Client,
}

/// Live presence state for one connected co-author.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerPresence {
    pub peer_id: String,
    pub author: String,
    pub color: String,
    pub para: usize,
    pub off: usize,
    pub is_host: bool,
}

/// Read-only status snapshot exposed to the UI, status bar, CLI, and MCP tools.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollabSnapshot {
    pub active: bool,
    pub role: CollabRole,
    pub url: String,
    pub bind_addr: String,
    pub port: u16,
    pub peer_id: String,
    pub author: String,
    pub rev: u64,
    pub peers: Vec<PeerPresence>,
    pub last_error: Option<String>,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum WireMsg {
    Hello {
        peer_id: String,
        author: String,
        color: String,
        #[serde(default)]
        token: String,
        para: usize,
        off: usize,
    },
    Welcome {
        rev: u64,
        doc_json: String,
        peers: Vec<PeerPresence>,
    },
    Op {
        peer_id: String,
        author: String,
        rev: u64,
        command: String,
        params: Value,
        sel: Selection,
    },
    Presence {
        peer_id: String,
        author: String,
        color: String,
        para: usize,
        off: usize,
    },
    Peers {
        peers: Vec<PeerPresence>,
    },
    Error {
        message: String,
    },
}

/// Commands allowed to propagate between live co-authoring peers.
/// Blocks filesystem, process, macro execution, and UI-only commands so remote peers can only
/// edit the shared document content and formatting.
pub fn is_shared_command(id: &str) -> bool {
    let blocked_prefix = id.starts_with("file.")
        || id.starts_with("collab.")
        || id.starts_with("ui.")
        || id.starts_with("view.")
        || id.starts_with("window.")
        || id.starts_with("tools.");
    !blocked_prefix && !matches!(id, "edit.undo" | "edit.redo" | "edit.repeat")
}

#[cfg(not(target_arch = "wasm32"))]
fn color_for_peer(seed: &str) -> String {
    let hash = seed.bytes().fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
    PEER_COLORS.get(hash % PEER_COLORS.len()).copied().unwrap_or("#156082").to_string()
}

#[cfg(not(target_arch = "wasm32"))]
fn para_and_off(sel: &Selection) -> (usize, usize) {
    let para = sel.focus.path.0.first().copied().unwrap_or(0) as usize;
    (para, sel.focus.off)
}

#[cfg(any(test, not(target_arch = "wasm32")))]
fn ws_accept_key(client_key: &str) -> String {
    let mut input = Vec::with_capacity(client_key.len() + WS_GUID.len());
    input.extend_from_slice(client_key.trim().as_bytes());
    input.extend_from_slice(WS_GUID.as_bytes());
    base64_encode(&sha1_digest(&input))
}

/// Pure-Rust FIPS 180-4 SHA-1 used exclusively for RFC 6455 WebSocket `Sec-WebSocket-Accept`.
#[cfg(any(test, not(target_arch = "wasm32")))]
fn sha1_digest(data: &[u8]) -> [u8; 20] {
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let mut h: [u32; 5] = [0x6745_2301, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476, 0xC3D2_E1F0];
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for (slot, word) in w.iter_mut().take(16).zip(chunk.chunks_exact(4)) {
            if let Ok(arr) = <[u8; 4]>::try_from(word) {
                *slot = u32::from_be_bytes(arr);
            }
        }
        for i in 16..80 {
            let v = w.get(i - 3).copied().unwrap_or(0)
                ^ w.get(i - 8).copied().unwrap_or(0)
                ^ w.get(i - 14).copied().unwrap_or(0)
                ^ w.get(i - 16).copied().unwrap_or(0);
            if let Some(slot) = w.get_mut(i) {
                *slot = v.rotate_left(1);
            }
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A82_7999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC_u32),
                _ => (b ^ c ^ d, 0xCA62_C1D6u32),
            };
            let temp = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h = [
            h[0].wrapping_add(a),
            h[1].wrapping_add(b),
            h[2].wrapping_add(c),
            h[3].wrapping_add(d),
            h[4].wrapping_add(e),
        ];
    }
    let mut out = [0u8; 20];
    for (dest, word) in out.chunks_exact_mut(4).zip(h) {
        dest.copy_from_slice(&word.to_be_bytes());
    }
    out
}

#[cfg(any(test, not(target_arch = "wasm32")))]
fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk.first().copied().unwrap_or(0) as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        let ch = |idx: u32| TABLE.get((idx & 63) as usize).copied().unwrap_or(b'A') as char;
        out.push(ch(n >> 18));
        out.push(ch(n >> 12));
        if chunk.len() > 1 {
            out.push(ch(n >> 6));
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(ch(n));
        } else {
            out.push('=');
        }
    }
    out
}

// ================================================================================================
// Native (Desktop / CLI / Server) RFC 6455 TCP WebSocket implementation
// ================================================================================================

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::collections::BTreeMap;
    use std::io::{self, Read, Write};
    use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{Arc, Mutex, mpsc};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    use serde_json::Value;
    use wordcraft_doc::Document;

    use super::{
        CollabRole, CollabSnapshot, MAX_FRAME_BYTES, PeerPresence, WireMsg, base64_encode, color_for_peer, is_shared_command, para_and_off,
        ws_accept_key,
    };
    use crate::doc_state::Selection;
    use crate::{CmdError, Session};

    static PEER_SEQ: AtomicU64 = AtomicU64::new(1);

    fn next_peer_id() -> String {
        let seq = PEER_SEQ.fetch_add(1, Ordering::Relaxed);
        let ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        format!("peer-{:x}-{seq}", ms & 0xFFFF_FFFF)
    }

    fn detect_lan_ip() -> IpAddr {
        if let Ok(sock) = UdpSocket::bind("0.0.0.0:0")
            && sock.connect("192.0.2.1:80").is_ok()
            && let Ok(local) = sock.local_addr()
            && !local.ip().is_loopback()
        {
            return local.ip();
        }
        IpAddr::V4(Ipv4Addr::LOCALHOST)
    }

    enum InboundEvent {
        Op {
            command: String,
            params: Value,
            sel: Selection,
            rev: u64,
        },
        Peers(Vec<PeerPresence>),
        Presence(PeerPresence),
        Disconnected(String),
    }

    struct ClientEntry {
        presence: PeerPresence,
        tx: mpsc::Sender<String>,
    }

    struct HostShared {
        token: String,
        rev: u64,
        latest_doc_json: String,
        host_peer: PeerPresence,
        clients: BTreeMap<String, ClientEntry>,
    }

    impl HostShared {
        fn roster(&self) -> Vec<PeerPresence> {
            let mut list = Vec::with_capacity(1 + self.clients.len());
            list.push(self.host_peer.clone());
            for c in self.clients.values() {
                list.push(c.presence.clone());
            }
            list
        }

        fn broadcast(&self, except_peer: Option<&str>, payload: &str) {
            for (id, entry) in &self.clients {
                if except_peer.is_some_and(|ex| ex == id) {
                    continue;
                }
                let _ = entry.tx.send(payload.to_string());
            }
        }
    }

    enum Transport {
        Host {
            shared: Arc<Mutex<HostShared>>,
        },
        Client {
            outbound: mpsc::Sender<String>,
        },
    }

    /// Live co-authoring state attached to a [`Session`].
    #[derive(Default)]
    pub struct CollabState {
        role: CollabRole,
        url: String,
        bind_addr: String,
        port: u16,
        peer_id: String,
        author: String,
        color: String,
        rev: u64,
        peers: Vec<PeerPresence>,
        last_error: Option<String>,
        stop: Option<Arc<AtomicBool>>,
        inbox: Option<mpsc::Receiver<InboundEvent>>,
        transport: Option<Transport>,
        /// True while replaying a remote op so `Session::run` does not echo it back.
        pub(crate) applying_remote: bool,
    }

    impl Drop for CollabState {
        fn drop(&mut self) {
            self.leave();
        }
    }

    impl CollabState {
        /// Whether a live LAN co-authoring session is currently active.
        pub fn is_active(&self) -> bool {
            self.role != CollabRole::Offline
        }

        /// Number of connected peers including the local author.
        pub fn peer_count(&self) -> usize {
            self.peers.len()
        }

        /// Snapshot of the live co-authoring session for UI and command responses.
        pub fn snapshot(&self) -> CollabSnapshot {
            CollabSnapshot {
                active: self.is_active(),
                role: self.role,
                url: self.url.clone(),
                bind_addr: self.bind_addr.clone(),
                port: self.port,
                peer_id: self.peer_id.clone(),
                author: self.author.clone(),
                rev: self.rev,
                peers: self.peers.clone(),
                last_error: self.last_error.clone(),
            }
        }

        /// Stops any active host or client session cleanly.
        pub fn leave(&mut self) {
            if let Some(flag) = self.stop.take() {
                flag.store(true, Ordering::SeqCst);
            }
            self.transport = None;
            self.inbox = None;
            self.role = CollabRole::Offline;
            self.url.clear();
            self.bind_addr.clear();
            self.port = 0;
            self.peers.clear();
        }

        /// Starts hosting a pure-Rust RFC 6455 WebSocket co-authoring session on the local LAN.
        pub fn start_host(
            &mut self,
            doc: &Document,
            sel: &Selection,
            author: String,
            bind: &str,
            token: String,
        ) -> Result<CollabSnapshot, CmdError> {
            self.leave();
            let listener = TcpListener::bind(bind).map_err(|e| CmdError::Failed(format!("could not bind `{bind}`: {e}")))?;
            listener
                .set_nonblocking(true)
                .map_err(|e| CmdError::Failed(format!("failed to configure listener: {e}")))?;
            let local_addr = listener.local_addr().map_err(|e| CmdError::Failed(e.to_string()))?;
            let port = local_addr.port();
            let advertised_ip = if local_addr.ip().is_unspecified() { detect_lan_ip() } else { local_addr.ip() };
            let url = format!("ws://{advertised_ip}:{port}");

            let peer_id = next_peer_id();
            let color = color_for_peer(&peer_id);
            let (para, off) = para_and_off(sel);
            let host_peer = PeerPresence { peer_id: peer_id.clone(), author: author.clone(), color: color.clone(), para, off, is_host: true };
            let doc_json = serde_json::to_string(doc).map_err(|e| CmdError::Failed(format!("serialize document: {e}")))?;

            let shared = Arc::new(Mutex::new(HostShared {
                token,
                rev: 1,
                latest_doc_json: doc_json,
                host_peer: host_peer.clone(),
                clients: BTreeMap::new(),
            }));
            let stop = Arc::new(AtomicBool::new(false));
            let (in_tx, in_rx) = mpsc::channel();

            let accept_shared = Arc::clone(&shared);
            let accept_stop = Arc::clone(&stop);
            std::thread::Builder::new()
                .name("folio-collab-host".into())
                .spawn(move || host_accept_loop(listener, accept_shared, accept_stop, in_tx))
                .map_err(|e| CmdError::Failed(format!("failed to start host thread: {e}")))?;

            self.role = CollabRole::Host;
            self.url = url;
            self.bind_addr = local_addr.to_string();
            self.port = port;
            self.peer_id = peer_id;
            self.author = author;
            self.color = color;
            self.rev = 1;
            self.peers = vec![host_peer];
            self.last_error = None;
            self.stop = Some(stop);
            self.inbox = Some(in_rx);
            self.transport = Some(Transport::Host { shared });
            Ok(self.snapshot())
        }

        /// Connects to a host's `ws://host:port` co-authoring room and returns the synced document.
        pub fn join_session(
            &mut self,
            url: &str,
            author: String,
            token: String,
            sel: &Selection,
        ) -> Result<(Document, CollabSnapshot), CmdError> {
            self.leave();
            let (host_header, addr, path) = parse_ws_url(url)?;
            let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5))
                .map_err(|e| CmdError::Failed(format!("could not connect to `{url}`: {e}")))?;
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
            ws_client_handshake(&mut stream, &host_header, &path)?;

            let peer_id = next_peer_id();
            let color = color_for_peer(&peer_id);
            let (para, off) = para_and_off(sel);
            let hello = WireMsg::Hello { peer_id: peer_id.clone(), author: author.clone(), color: color.clone(), token, para, off };
            let hello_json = serde_json::to_string(&hello).map_err(|e| CmdError::Failed(e.to_string()))?;
            write_ws_frame(&mut stream, 0x1, hello_json.as_bytes(), true).map_err(|e| CmdError::Failed(format!("handshake send failed: {e}")))?;

            let welcome_raw = read_text_frame_blocking(&mut stream)?;
            let welcome: WireMsg =
                serde_json::from_str(&welcome_raw).map_err(|e| CmdError::Failed(format!("invalid welcome packet: {e}")))?;
            let (rev, doc, peers) = match welcome {
                WireMsg::Welcome { rev, doc_json, peers } => {
                    let doc: Document = serde_json::from_str(&doc_json).map_err(|e| CmdError::Failed(format!("invalid document sync: {e}")))?;
                    (rev, doc, peers)
                }
                WireMsg::Error { message } => return Err(CmdError::Failed(message)),
                _ => return Err(CmdError::Failed("unexpected initial frame from co-authoring host".into())),
            };

            let _ = stream.set_read_timeout(Some(Duration::from_millis(40)));
            let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
            let reader_stream = stream.try_clone().map_err(|e| CmdError::Failed(e.to_string()))?;

            let stop = Arc::new(AtomicBool::new(false));
            let (in_tx, in_rx) = mpsc::channel();
            let (out_tx, out_rx) = mpsc::channel::<String>();

            let r_stop = Arc::clone(&stop);
            std::thread::Builder::new()
                .name("folio-collab-read".into())
                .spawn(move || client_read_loop(reader_stream, r_stop, in_tx))
                .map_err(|e| CmdError::Failed(format!("failed to start reader thread: {e}")))?;

            let w_stop = Arc::clone(&stop);
            std::thread::Builder::new()
                .name("folio-collab-write".into())
                .spawn(move || client_write_loop(stream, w_stop, out_rx))
                .map_err(|e| CmdError::Failed(format!("failed to start writer thread: {e}")))?;

            self.role = CollabRole::Client;
            self.url = format!("ws://{host_header}{path}");
            self.bind_addr = addr.to_string();
            self.port = addr.port();
            self.peer_id = peer_id;
            self.author = author;
            self.color = color;
            self.rev = rev;
            self.peers = peers;
            self.last_error = None;
            self.stop = Some(stop);
            self.inbox = Some(in_rx);
            self.transport = Some(Transport::Client { outbound: out_tx });
            Ok((doc, self.snapshot()))
        }

        /// Broadcasts a locally applied document command to all connected peers.
        pub(crate) fn broadcast_local_op(&mut self, doc: &Document, command: &str, params: &Value, sel: &Selection) {
            if !self.is_active() || self.applying_remote || !is_shared_command(command) {
                return;
            }
            self.rev = self.rev.saturating_add(1);
            let msg = WireMsg::Op {
                peer_id: self.peer_id.clone(),
                author: self.author.clone(),
                rev: self.rev,
                command: command.to_string(),
                params: params.clone(),
                sel: sel.clone(),
            };
            let Ok(payload) = serde_json::to_string(&msg) else { return };
            match &self.transport {
                Some(Transport::Host { shared }) => {
                    if let Ok(mut guard) = shared.lock() {
                        guard.rev = self.rev;
                        if let Ok(snap) = serde_json::to_string(doc) {
                            guard.latest_doc_json = snap;
                        }
                        guard.broadcast(None, &payload);
                    }
                }
                Some(Transport::Client { outbound }) => {
                    let _ = outbound.send(payload);
                }
                None => {}
            }
        }

        /// Publishes the local author's caret location to connected peers.
        pub(crate) fn broadcast_presence(&mut self, sel: &Selection) {
            if !self.is_active() || self.applying_remote {
                return;
            }
            let (para, off) = para_and_off(sel);
            for p in &mut self.peers {
                if p.peer_id == self.peer_id {
                    p.para = para;
                    p.off = off;
                }
            }
            let msg = WireMsg::Presence { peer_id: self.peer_id.clone(), author: self.author.clone(), color: self.color.clone(), para, off };
            let Ok(payload) = serde_json::to_string(&msg) else { return };
            match &self.transport {
                Some(Transport::Host { shared }) => {
                    if let Ok(mut guard) = shared.lock() {
                        guard.host_peer.para = para;
                        guard.host_peer.off = off;
                        guard.broadcast(None, &payload);
                    }
                }
                Some(Transport::Client { outbound }) => {
                    let _ = outbound.send(payload);
                }
                None => {}
            }
        }

        /// Refreshes the host's document snapshot after applying a remote peer's edit.
        pub(crate) fn update_host_snapshot(&self, doc: &Document) {
            if let Some(Transport::Host { shared }) = &self.transport
                && let Ok(mut guard) = shared.lock()
                && let Ok(snap) = serde_json::to_string(doc)
            {
                guard.latest_doc_json = snap;
            }
        }
    }

    /// Drains pending incoming WebSocket events into `session` without blocking the UI frame.
    /// Returns the number of remote document ops applied.
    pub fn poll_session(session: &mut Session) -> usize {
        let mut events = Vec::new();
        if let Some(rx) = &session.collab.inbox {
            while let Ok(ev) = rx.try_recv() {
                events.push(ev);
            }
        }
        if events.is_empty() {
            return 0;
        }
        let mut applied_ops = 0usize;
        for ev in events {
            match ev {
                InboundEvent::Peers(peers) => {
                    session.collab.peers = peers;
                }
                InboundEvent::Presence(peer) => {
                    if let Some(existing) = session.collab.peers.iter_mut().find(|p| p.peer_id == peer.peer_id) {
                        existing.para = peer.para;
                        existing.off = peer.off;
                        existing.author = peer.author;
                    } else {
                        session.collab.peers.push(peer);
                    }
                }
                InboundEvent::Disconnected(reason) => {
                    session.collab.last_error = Some(reason);
                    session.collab.leave();
                }
                InboundEvent::Op { command, params, sel, rev } => {
                    if !is_shared_command(&command) {
                        continue;
                    }
                    let saved_sel = session.sel.clone();
                    session.sel = sel;
                    session.clamp_selection();
                    session.collab.applying_remote = true;
                    let ran = session.run(&command, &params);
                    session.collab.applying_remote = false;
                    if ran.is_ok() {
                        applied_ops += 1;
                        session.collab.rev = session.collab.rev.max(rev);
                        session.collab.update_host_snapshot(&session.doc);
                    }
                    session.sel = saved_sel;
                    session.clamp_selection();
                }
            }
        }
        applied_ops
    }

    fn host_accept_loop(
        listener: TcpListener,
        shared: Arc<Mutex<HostShared>>,
        stop: Arc<AtomicBool>,
        host_inbox: mpsc::Sender<InboundEvent>,
    ) {
        while !stop.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _addr)) => {
                    let s_shared = Arc::clone(&shared);
                    let s_stop = Arc::clone(&stop);
                    let s_inbox = host_inbox.clone();
                    let _ = std::thread::Builder::new()
                        .name("folio-collab-peer".into())
                        .spawn(move || handle_host_peer(stream, s_shared, s_stop, s_inbox));
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(15));
                }
                Err(_) => break,
            }
        }
    }

    fn handle_host_peer(
        mut stream: TcpStream,
        shared: Arc<Mutex<HostShared>>,
        stop: Arc<AtomicBool>,
        host_inbox: mpsc::Sender<InboundEvent>,
    ) {
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
        if ws_server_handshake(&mut stream).is_err() {
            return;
        }
        let Ok(raw_hello) = read_text_frame_blocking(&mut stream) else { return };
        let Ok(WireMsg::Hello { peer_id, author, color, token, para, off }) = serde_json::from_str::<WireMsg>(&raw_hello) else {
            return;
        };
        let (out_tx, out_rx) = mpsc::channel::<String>();
        let presence = PeerPresence { peer_id: peer_id.clone(), author, color, para, off, is_host: false };

        let (welcome_json, roster) = {
            let Ok(mut guard) = shared.lock() else { return };
            if !guard.token.is_empty() && guard.token != token {
                let err_msg = WireMsg::Error { message: "Invalid room passcode".into() };
                if let Ok(txt) = serde_json::to_string(&err_msg) {
                    let _ = write_ws_frame(&mut stream, 0x1, txt.as_bytes(), false);
                }
                return;
            }
            guard.clients.insert(peer_id.clone(), ClientEntry { presence: presence.clone(), tx: out_tx });
            let roster = guard.roster();
            let welcome = WireMsg::Welcome { rev: guard.rev, doc_json: guard.latest_doc_json.clone(), peers: roster.clone() };
            let peers_msg = WireMsg::Peers { peers: roster.clone() };
            let Ok(wj) = serde_json::to_string(&welcome) else { return };
            if let Ok(pj) = serde_json::to_string(&peers_msg) {
                guard.broadcast(Some(&peer_id), &pj);
            }
            (wj, roster)
        };
        let _ = host_inbox.send(InboundEvent::Peers(roster));
        if write_ws_frame(&mut stream, 0x1, welcome_json.as_bytes(), false).is_err() {
            remove_host_peer(&shared, &peer_id, &host_inbox);
            return;
        }
        let _ = stream.set_read_timeout(Some(Duration::from_millis(40)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
        let Ok(mut writer) = stream.try_clone() else {
            remove_host_peer(&shared, &peer_id, &host_inbox);
            return;
        };

        let peer_stop = Arc::new(AtomicBool::new(false));
        let w_stop = Arc::clone(&stop);
        let w_peer_stop = Arc::clone(&peer_stop);
        let _ = std::thread::Builder::new().name("folio-collab-peer-tx".into()).spawn(move || {
            while !w_stop.load(Ordering::Relaxed) && !w_peer_stop.load(Ordering::Relaxed) {
                match out_rx.recv_timeout(Duration::from_millis(40)) {
                    Ok(txt) => {
                        if write_ws_frame(&mut writer, 0x1, txt.as_bytes(), false).is_err() {
                            break;
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
        });

        while !stop.load(Ordering::Relaxed) {
            match read_ws_frame(&mut stream) {
                Ok(WsFrame::Text(txt)) => {
                    dispatch_host_inbound(&txt, &peer_id, &shared, &host_inbox);
                }
                Ok(WsFrame::Ping(data)) => {
                    let _ = write_ws_frame(&mut stream, 0xA, &data, false);
                }
                Ok(WsFrame::Pong) => {}
                Ok(WsFrame::Close) => break,
                Err(e) if is_timeout(&e) => {}
                Err(_) => break,
            }
        }
        peer_stop.store(true, Ordering::SeqCst);
        remove_host_peer(&shared, &peer_id, &host_inbox);
    }

    fn dispatch_host_inbound(raw: &str, sender_id: &str, shared: &Arc<Mutex<HostShared>>, host_inbox: &mpsc::Sender<InboundEvent>) {
        let Ok(msg) = serde_json::from_str::<WireMsg>(raw) else { return };
        match msg {
            WireMsg::Op { peer_id, author, command, params, sel, .. } => {
                if !is_shared_command(&command) {
                    return;
                }
                let next_rev = if let Ok(mut guard) = shared.lock() {
                    guard.rev = guard.rev.saturating_add(1);
                    let rev = guard.rev;
                    let relay = WireMsg::Op { peer_id, author, rev, command: command.clone(), params: params.clone(), sel: sel.clone() };
                    if let Ok(txt) = serde_json::to_string(&relay) {
                        guard.broadcast(Some(sender_id), &txt);
                    }
                    rev
                } else {
                    return;
                };
                let _ = host_inbox.send(InboundEvent::Op { command, params, sel, rev: next_rev });
            }
            WireMsg::Presence { peer_id, author, color, para, off } => {
                if let Ok(mut guard) = shared.lock() {
                    if let Some(entry) = guard.clients.get_mut(sender_id) {
                        entry.presence.para = para;
                        entry.presence.off = off;
                    }
                    guard.broadcast(Some(sender_id), raw);
                }
                let _ = host_inbox.send(InboundEvent::Presence(PeerPresence { peer_id, author, color, para, off, is_host: false }));
            }
            _ => {}
        }
    }

    fn remove_host_peer(shared: &Arc<Mutex<HostShared>>, peer_id: &str, host_inbox: &mpsc::Sender<InboundEvent>) {
        if let Ok(mut guard) = shared.lock() {
            guard.clients.remove(peer_id);
            let roster = guard.roster();
            if let Ok(txt) = serde_json::to_string(&WireMsg::Peers { peers: roster.clone() }) {
                guard.broadcast(None, &txt);
            }
            let _ = host_inbox.send(InboundEvent::Peers(roster));
        }
    }

    fn client_read_loop(mut stream: TcpStream, stop: Arc<AtomicBool>, inbox: mpsc::Sender<InboundEvent>) {
        while !stop.load(Ordering::Relaxed) {
            match read_ws_frame(&mut stream) {
                Ok(WsFrame::Text(txt)) => {
                    let Ok(msg) = serde_json::from_str::<WireMsg>(&txt) else { continue };
                    match msg {
                        WireMsg::Op { command, params, sel, rev, .. } => {
                            let _ = inbox.send(InboundEvent::Op { command, params, sel, rev });
                        }
                        WireMsg::Peers { peers } => {
                            let _ = inbox.send(InboundEvent::Peers(peers));
                        }
                        WireMsg::Presence { peer_id, author, color, para, off } => {
                            let _ = inbox.send(InboundEvent::Presence(PeerPresence { peer_id, author, color, para, off, is_host: false }));
                        }
                        WireMsg::Error { message } => {
                            let _ = inbox.send(InboundEvent::Disconnected(message));
                            break;
                        }
                        _ => {}
                    }
                }
                Ok(WsFrame::Ping(data)) => {
                    let _ = write_ws_frame(&mut stream, 0xA, &data, true);
                }
                Ok(WsFrame::Pong) => {}
                Ok(WsFrame::Close) => {
                    let _ = inbox.send(InboundEvent::Disconnected("Host closed the co-authoring session".into()));
                    break;
                }
                Err(e) if is_timeout(&e) => {}
                Err(_) => {
                    if !stop.load(Ordering::Relaxed) {
                        let _ = inbox.send(InboundEvent::Disconnected("Disconnected from co-authoring host".into()));
                    }
                    break;
                }
            }
        }
    }

    fn client_write_loop(mut stream: TcpStream, stop: Arc<AtomicBool>, out_rx: mpsc::Receiver<String>) {
        while !stop.load(Ordering::Relaxed) {
            match out_rx.recv_timeout(Duration::from_millis(40)) {
                Ok(txt) => {
                    if write_ws_frame(&mut stream, 0x1, txt.as_bytes(), true).is_err() {
                        break;
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        let _ = write_ws_frame(&mut stream, 0x8, &[], true);
    }

    fn is_timeout(err: &io::Error) -> bool {
        matches!(err.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut)
    }

    fn parse_ws_url(raw: &str) -> Result<(String, SocketAddr, String), CmdError> {
        let trimmed = raw.trim();
        if trimmed.len() > 512 {
            return Err(CmdError::Params("WebSocket URL too long".into()));
        }
        let rest = trimmed.strip_prefix("ws://").or_else(|| trimmed.strip_prefix("http://")).unwrap_or(trimmed);
        let (host_port, path) = match rest.find('/') {
            Some(idx) => (rest.get(..idx).unwrap_or(""), rest.get(idx..).unwrap_or("/")),
            None => (rest, "/"),
        };
        if host_port.is_empty() || !host_port.contains(':') {
            return Err(CmdError::Params("WebSocket URL must include host:port (example: ws://192.168.1.25:48120)".into()));
        }
        use std::net::ToSocketAddrs;
        let addr = host_port
            .to_socket_addrs()
            .map_err(|e| CmdError::Params(format!("invalid host `{host_port}`: {e}")))?
            .next()
            .ok_or_else(|| CmdError::Params(format!("could not resolve `{host_port}`")))?;
        Ok((host_port.to_string(), addr, path.to_string()))
    }

    fn read_http_headers(stream: &mut TcpStream) -> io::Result<String> {
        let mut buf = Vec::with_capacity(512);
        let mut byte = [0u8; 1];
        while buf.len() < 8192 {
            stream.read_exact(&mut byte)?;
            buf.push(byte[0]);
            if buf.ends_with(b"\r\n\r\n") {
                return Ok(String::from_utf8_lossy(&buf).into_owned());
            }
        }
        Err(io::Error::new(io::ErrorKind::InvalidData, "HTTP handshake header too large"))
    }

    fn ws_server_handshake(stream: &mut TcpStream) -> io::Result<()> {
        let req = read_http_headers(stream)?;
        let key = req
            .lines()
            .find_map(|line| {
                let (k, v) = line.split_once(':')?;
                k.trim().eq_ignore_ascii_case("Sec-WebSocket-Key").then(|| v.trim().to_string())
            })
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing Sec-WebSocket-Key"))?;
        let accept = ws_accept_key(&key);
        let resp = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
        );
        stream.write_all(resp.as_bytes())?;
        stream.flush()
    }

    fn ws_client_handshake(stream: &mut TcpStream, host: &str, path: &str) -> Result<(), CmdError> {
        let nonce_seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0u128, |d| d.as_nanos());
        let key = base64_encode(&nonce_seed.to_be_bytes());
        let req = format!(
            "GET {path} HTTP/1.1\r\nHost: {host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
        );
        stream.write_all(req.as_bytes()).map_err(|e| CmdError::Failed(format!("WebSocket upgrade failed: {e}")))?;
        stream.flush().map_err(|e| CmdError::Failed(e.to_string()))?;
        let resp = read_http_headers(stream).map_err(|e| CmdError::Failed(format!("WebSocket upgrade response error: {e}")))?;
        let first_line = resp.lines().next().unwrap_or("");
        if !first_line.contains("101") {
            return Err(CmdError::Failed(format!("server rejected WebSocket upgrade: {first_line}")));
        }
        let expected = ws_accept_key(&key);
        let got = resp.lines().find_map(|line| {
            let (k, v) = line.split_once(':')?;
            k.trim().eq_ignore_ascii_case("Sec-WebSocket-Accept").then(|| v.trim())
        });
        if got != Some(expected.as_str()) {
            return Err(CmdError::Failed("invalid Sec-WebSocket-Accept handshake token".into()));
        }
        Ok(())
    }

    enum WsFrame {
        Text(String),
        Ping(Vec<u8>),
        Pong,
        Close,
    }

    fn read_text_frame_blocking(stream: &mut TcpStream) -> Result<String, CmdError> {
        match read_ws_frame(stream).map_err(|e| CmdError::Failed(format!("WebSocket read error: {e}")))? {
            WsFrame::Text(txt) => Ok(txt),
            WsFrame::Close => Err(CmdError::Failed("peer closed connection during handshake".into())),
            _ => Err(CmdError::Failed("expected text frame during handshake".into())),
        }
    }

    fn read_ws_frame(stream: &mut TcpStream) -> io::Result<WsFrame> {
        let mut head = [0u8; 2];
        stream.read_exact(&mut head)?;
        let opcode = head[0] & 0x0F;
        let masked = (head[1] & 0x80) != 0;
        let len_code = head[1] & 0x7F;
        let payload_len: usize = match len_code {
            0..=125 => len_code as usize,
            126 => {
                let mut ext = [0u8; 2];
                stream.read_exact(&mut ext)?;
                u16::from_be_bytes(ext) as usize
            }
            _ => {
                let mut ext = [0u8; 8];
                stream.read_exact(&mut ext)?;
                let raw = u64::from_be_bytes(ext);
                usize::try_from(raw).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "frame too large"))?
            }
        };
        if payload_len > MAX_FRAME_BYTES {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "WebSocket frame exceeds limit"));
        }
        let mask_key = if masked {
            let mut k = [0u8; 4];
            stream.read_exact(&mut k)?;
            Some(k)
        } else {
            None
        };
        let mut payload = vec![0u8; payload_len];
        if payload_len > 0 {
            stream.read_exact(&mut payload)?;
        }
        if let Some(k) = mask_key {
            for (idx, b) in payload.iter_mut().enumerate() {
                if let Some(&m) = k.get(idx & 3) {
                    *b ^= m;
                }
            }
        }
        match opcode {
            0x1 => String::from_utf8(payload).map(WsFrame::Text).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid UTF-8")),
            0x8 => Ok(WsFrame::Close),
            0x9 => Ok(WsFrame::Ping(payload)),
            0xA => Ok(WsFrame::Pong),
            _ => Err(io::Error::new(io::ErrorKind::InvalidData, format!("unsupported opcode {opcode}"))),
        }
    }

    fn write_ws_frame(stream: &mut TcpStream, opcode: u8, payload: &[u8], masked: bool) -> io::Result<()> {
        let mut frame = Vec::with_capacity(payload.len() + 14);
        frame.push(0x80 | (opcode & 0x0F));
        let mask_bit = if masked { 0x80u8 } else { 0u8 };
        let len = payload.len();
        if len <= 125 {
            frame.push(mask_bit | (len as u8));
        } else if len <= u16::MAX as usize {
            frame.push(mask_bit | 126);
            frame.extend_from_slice(&(len as u16).to_be_bytes());
        } else {
            frame.push(mask_bit | 127);
            frame.extend_from_slice(&(len as u64).to_be_bytes());
        }
        if masked {
            let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0x5A3C_9E17u32, |d| d.subsec_nanos());
            let key = seed.to_be_bytes();
            frame.extend_from_slice(&key);
            for (idx, &b) in payload.iter().enumerate() {
                let m = key.get(idx & 3).copied().unwrap_or(0);
                frame.push(b ^ m);
            }
        } else {
            frame.extend_from_slice(payload);
        }
        stream.write_all(&frame)?;
        stream.flush()
    }
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use serde_json::Value;
    use wordcraft_doc::Document;

    use super::{CollabRole, CollabSnapshot};
    use crate::doc_state::Selection;
    use crate::{CmdError, Session};

    #[derive(Default)]
    pub struct CollabState {
        pub(crate) applying_remote: bool,
    }

    impl CollabState {
        pub fn is_active(&self) -> bool {
            false
        }
        pub fn peer_count(&self) -> usize {
            0
        }
        pub fn snapshot(&self) -> CollabSnapshot {
            CollabSnapshot { role: CollabRole::Offline, ..Default::default() }
        }
        pub fn leave(&mut self) {}
        pub fn start_host(&mut self, _: &Document, _: &Selection, _: String, _: &str, _: String) -> Result<CollabSnapshot, CmdError> {
            Err(CmdError::Disabled("LAN WebSocket hosting requires Folio desktop".into()))
        }
        pub fn join_session(&mut self, _: &str, _: String, _: String, _: &Selection) -> Result<(Document, CollabSnapshot), CmdError> {
            Err(CmdError::Disabled("LAN WebSocket co-authoring requires Folio desktop".into()))
        }
        pub(crate) fn broadcast_local_op(&mut self, _: &Document, _: &str, _: &Value, _: &Selection) {}
        pub(crate) fn broadcast_presence(&mut self, _: &Selection) {}
    }

    pub fn poll_session(_session: &mut Session) -> usize {
        0
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::{CollabState, poll_session};
#[cfg(target_arch = "wasm32")]
pub use wasm::{CollabState, poll_session};

/// Helper to build a JSON representation of [`CollabSnapshot`].
pub fn snapshot_json(snap: &CollabSnapshot) -> Value {
    serde_json::to_value(snap).unwrap_or_else(|_| json!({"active": snap.active}))
}

#[cfg(test)]
mod tests {
    use super::ws_accept_key;

    #[test]
    fn rfc6455_handshake_accept_matches_spec_vector() {
        // RFC 6455 Section 1.3 official test vector.
        assert_eq!(ws_accept_key("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn two_sessions_coauthor_live_over_rfc6455_websocket() {
        use std::time::Duration;

        use serde_json::json;
        use wordcraft_doc::{Document, StoryRef};

        use crate::Session;

        let mut alice = Session::new(Document::from_text("Shared draft:"));
        alice.author = "Alice".into();

        // Host on loopback ephemeral port with room passcode.
        let hosted = alice.run("collab.host", &json!({"bind": "127.0.0.1:0", "author": "Alice", "token": "folio-room"})).expect("host");
        let url = hosted["url"].as_str().expect("ws url").to_string();
        assert!(url.starts_with("ws://127.0.0.1:"));
        assert_eq!(hosted["active"], true);

        // Wrong passcode must be rejected cleanly.
        let mut intruder = Session::new(Document::new());
        assert!(intruder.run("collab.join", &json!({"url": &url, "author": "Eve", "token": "wrong"})).is_err());

        // Bob joins with valid passcode and immediately receives Alice's document snapshot.
        let mut bob = Session::new(Document::new());
        let joined = bob.run("collab.join", &json!({"url": &url, "author": "Bob", "token": "folio-room"})).expect("join");
        assert_eq!(joined["active"], true);
        assert_eq!(bob.doc.plain_text(StoryRef::Body), "Shared draft:");

        // Alice inserts text at the end -> Bob receives it over live WebSocket!
        alice.run("caret.docEnd", &json!({})).unwrap();
        alice.run("text.insert", &json!({"text": " hello from Alice"})).unwrap();
        for _ in 0..40 {
            bob.poll_collab();
            if bob.doc.plain_text(StoryRef::Body).contains("hello from Alice") {
                break;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        assert_eq!(bob.doc.plain_text(StoryRef::Body), "Shared draft: hello from Alice");

        // Bob inserts text at the end -> Alice receives it over live WebSocket!
        bob.run("caret.docEnd", &json!({})).unwrap();
        bob.run("text.insert", &json!({"text": " & Bob!"})).unwrap();
        for _ in 0..40 {
            alice.poll_collab();
            if alice.doc.plain_text(StoryRef::Body).contains("& Bob!") {
                break;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        assert_eq!(alice.doc.plain_text(StoryRef::Body), "Shared draft: hello from Alice & Bob!");

        // Presence roster reflects both peers.
        let st = alice.run("collab.status", &json!({})).unwrap();
        assert_eq!(st["peers"].as_array().map_or(0, Vec::len), 2);

        // Clean shutdown on both sides.
        bob.run("collab.leave", &json!({})).unwrap();
        alice.run("collab.leave", &json!({})).unwrap();
        assert!(!alice.collab.is_active());
        assert!(!bob.collab.is_active());
    }
}
