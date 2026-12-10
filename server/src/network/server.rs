//! Network Server / Servidor de Red
//! ==================================
//! Async TCP and WebSocket server powered by Tokio and tokio-tungstenite.
//! See Requirements: 2.1, 2.8

use futures_util::{SinkExt, StreamExt};
use valkryn_shared::errors::NetworkError;
use valkryn_shared::network::{Disconnect, DisconnectReason, Packet, PacketPayload};
use valkryn_shared::serialization::{
    deserialize_packet, read_packet, serialize_packet, write_packet, MAX_PACKET_SIZE,
};
use valkryn_shared::types::{ClientId, ZoneId};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, mpsc};
use tokio_tungstenite::tungstenite::Message;
use tracing::{debug, info, warn};

/// Incoming packet tagged with the sending client's ID.
#[derive(Debug, Clone)]
pub struct IncomingPacket {
    pub client_id: ClientId,
    pub packet: Packet,
}

#[derive(Debug)]
struct ClientHandle {
    sender: mpsc::Sender<Packet>,
    addr: SocketAddr,
    zone_id: Option<ZoneId>,
    connected_at: Instant,
}

struct NetworkServerInner {
    clients: RwLock<HashMap<ClientId, ClientHandle>>,
    max_connections: usize,
    incoming_tx: mpsc::Sender<IncomingPacket>,
    shutdown_tx: broadcast::Sender<()>,
}

/// Authoritative game network server supporting TCP and WebSocket transports.
#[derive(Clone)]
pub struct NetworkServer {
    inner: Arc<NetworkServerInner>,
}

impl NetworkServer {
    /// Create a new `NetworkServer` with the specified max connections and an incoming packet queue.
    pub fn new(max_connections: usize) -> (Self, mpsc::Receiver<IncomingPacket>) {
        let (incoming_tx, incoming_rx) = mpsc::channel(4096);
        let (shutdown_tx, _) = broadcast::channel(16);
        let server = Self {
            inner: Arc::new(NetworkServerInner {
                clients: RwLock::new(HashMap::new()),
                max_connections,
                incoming_tx,
                shutdown_tx,
            }),
        };
        (server, incoming_rx)
    }

    /// Start accepting raw framed TCP connections on `addr`.
    /// Returns the actual bound `SocketAddr` (useful when binding port `0`).
    pub async fn start_tcp(&self, addr: SocketAddr) -> Result<SocketAddr, NetworkError> {
        let listener = TcpListener::bind(addr)
            .await
            .map_err(|e| NetworkError::ConnectionRefused(e.to_string()))?;
        let bound_addr = listener
            .local_addr()
            .map_err(|e| NetworkError::InvalidAddress(e.to_string()))?;

        info!("TCP server listening on {}", bound_addr);

        let server = self.clone();
        let mut shutdown_rx = self.inner.shutdown_tx.subscribe();

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = shutdown_rx.recv() => {
                        info!("TCP accept loop shutting down");
                        break;
                    }
                    accepted = listener.accept() => {
                        match accepted {
                            Ok((stream, peer_addr)) => {
                                let srv = server.clone();
                                tokio::spawn(async move {
                                    srv.handle_tcp_connection(stream, peer_addr).await;
                                });
                            }
                            Err(e) => {
                                warn!("TCP accept error: {}", e);
                            }
                        }
                    }
                }
            }
        });

        Ok(bound_addr)
    }

    /// Start accepting WebSocket connections on `addr`.
    /// Returns the actual bound `SocketAddr`.
    pub async fn start_websocket(&self, addr: SocketAddr) -> Result<SocketAddr, NetworkError> {
        let listener = TcpListener::bind(addr)
            .await
            .map_err(|e| NetworkError::ConnectionRefused(e.to_string()))?;
        let bound_addr = listener
            .local_addr()
            .map_err(|e| NetworkError::InvalidAddress(e.to_string()))?;

        info!("WebSocket server listening on {}", bound_addr);

        let server = self.clone();
        let mut shutdown_rx = self.inner.shutdown_tx.subscribe();

        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = shutdown_rx.recv() => {
                        info!("WebSocket accept loop shutting down");
                        break;
                    }
                    accepted = listener.accept() => {
                        match accepted {
                            Ok((stream, peer_addr)) => {
                                let srv = server.clone();
                                tokio::spawn(async move {
                                    srv.handle_ws_connection(stream, peer_addr).await;
                                });
                            }
                            Err(e) => {
                                warn!("WebSocket accept error: {}", e);
                            }
                        }
                    }
                }
            }
        });

        Ok(bound_addr)
    }

    fn register_client(
        &self,
        addr: SocketAddr,
    ) -> Result<(ClientId, mpsc::Receiver<Packet>), DisconnectReason> {
        let mut clients = self.inner.clients.write();
        if clients.len() >= self.inner.max_connections {
            return Err(DisconnectReason::ServerFull);
        }
        let client_id = ClientId::new();
        let (tx, rx) = mpsc::channel(256);
        clients.insert(
            client_id,
            ClientHandle {
                sender: tx,
                addr,
                zone_id: None,
                connected_at: Instant::now(),
            },
        );
        Ok((client_id, rx))
    }

    fn remove_client(&self, client_id: ClientId) {
        if let Some(handle) = self.inner.clients.write().remove(&client_id) {
            debug!(
                "Client {} ({}) disconnected after {:?}",
                client_id,
                handle.addr,
                handle.connected_at.elapsed()
            );
        }
    }

    async fn handle_tcp_connection(&self, stream: TcpStream, peer_addr: SocketAddr) {
        let _ = stream.set_nodelay(true);
        let (client_id, mut out_rx) = match self.register_client(peer_addr) {
            Ok(pair) => pair,
            Err(reason) => {
                let mut stream = stream;
                let pkt = Packet::from_payload(PacketPayload::Disconnect(
                    Disconnect::from_reason(&reason),
                ));
                let _ = write_packet(&mut stream, &pkt).await;
                return;
            }
        };

        info!("TCP client {} connected from {}", client_id, peer_addr);
        let (mut reader, mut writer) = stream.into_split();
        let mut shutdown_rx = self.inner.shutdown_tx.subscribe();

        let writer_handle = tokio::spawn(async move {
            while let Some(pkt) = out_rx.recv().await {
                if write_packet(&mut writer, &pkt).await.is_err() {
                    break;
                }
            }
        });

        loop {
            tokio::select! {
                _ = shutdown_rx.recv() => break,
                res = read_packet(&mut reader) => {
                    match res {
                        Ok(packet) => {
                            let is_disconnect = matches!(packet.payload, PacketPayload::Disconnect(_));
                            if self.inner.incoming_tx.send(IncomingPacket { client_id, packet }).await.is_err() {
                                break;
                            }
                            if is_disconnect {
                                break;
                            }
                        }
                        Err(e) => {
                            debug!("TCP read ended for {}: {}", client_id, e);
                            break;
                        }
                    }
                }
            }
        }

        self.remove_client(client_id);
        writer_handle.abort();
    }

    async fn handle_ws_connection(&self, stream: TcpStream, peer_addr: SocketAddr) {
        let ws_stream = match tokio_tungstenite::accept_async(stream).await {
            Ok(ws) => ws,
            Err(e) => {
                warn!("WebSocket handshake failed from {}: {}", peer_addr, e);
                return;
            }
        };

        let (mut ws_write, mut ws_read) = ws_stream.split();
        let (client_id, mut out_rx) = match self.register_client(peer_addr) {
            Ok(pair) => pair,
            Err(reason) => {
                let pkt = Packet::from_payload(PacketPayload::Disconnect(
                    Disconnect::from_reason(&reason),
                ));
                if let Ok(bytes) = serialize_packet(&pkt) {
                    let _ = ws_write.send(Message::Binary(bytes)).await;
                }
                let _ = ws_write.close().await;
                return;
            }
        };

        info!("WebSocket client {} connected from {}", client_id, peer_addr);
        let mut shutdown_rx = self.inner.shutdown_tx.subscribe();

        let writer_handle = tokio::spawn(async move {
            while let Some(pkt) = out_rx.recv().await {
                match serialize_packet(&pkt) {
                    Ok(bytes) => {
                        if ws_write.send(Message::Binary(bytes)).await.is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        warn!("Failed to serialize outgoing WS packet: {}", e);
                    }
                }
            }
            let _ = ws_write.close().await;
        });

        loop {
            tokio::select! {
                _ = shutdown_rx.recv() => break,
                msg = ws_read.next() => {
                    match msg {
                        Some(Ok(Message::Binary(bytes))) => {
                            if bytes.len() > MAX_PACKET_SIZE {
                                warn!("Oversized WS packet from {}", client_id);
                                break;
                            }
                            match deserialize_packet(&bytes) {
                                Ok(packet) => {
                                    let is_disconnect = matches!(packet.payload, PacketPayload::Disconnect(_));
                                    if self.inner.incoming_tx.send(IncomingPacket { client_id, packet }).await.is_err() {
                                        break;
                                    }
                                    if is_disconnect {
                                        break;
                                    }
                                }
                                Err(e) => {
                                    warn!("Invalid WS packet from {}: {}", client_id, e);
                                    break;
                                }
                            }
                        }
                        Some(Ok(Message::Close(_))) | None => break,
                        Some(Ok(_)) => {}
                        Some(Err(e)) => {
                            debug!("WS read error for {}: {}", client_id, e);
                            break;
                        }
                    }
                }
            }
        }

        self.remove_client(client_id);
        writer_handle.abort();
    }

    /// Assign a connected client to a zone for zone-scoped broadcasts.
    pub fn set_client_zone(&self, client_id: ClientId, zone_id: ZoneId) {
        if let Some(client) = self.inner.clients.write().get_mut(&client_id) {
            client.zone_id = Some(zone_id);
        }
    }

    /// Send a packet to a single connected client.
    pub fn send_to(&self, client_id: ClientId, packet: Packet) -> Result<(), NetworkError> {
        let sender = {
            let clients = self.inner.clients.read();
            clients
                .get(&client_id)
                .map(|c| c.sender.clone())
                .ok_or_else(|| NetworkError::ConnectionClosed(format!("Client {} not connected", client_id)))?
        };
        sender
            .try_send(packet)
            .map_err(|e| NetworkError::ConnectionClosed(e.to_string()))
    }

    /// Broadcast a packet to all connected clients currently in `zone_id`.
    pub fn broadcast_zone(&self, zone_id: ZoneId, packet: &Packet) {
        let senders: Vec<mpsc::Sender<Packet>> = {
            let clients = self.inner.clients.read();
            clients
                .values()
                .filter(|c| c.zone_id == Some(zone_id))
                .map(|c| c.sender.clone())
                .collect()
        };
        for sender in senders {
            let _ = sender.try_send(packet.clone());
        }
    }

    /// Disconnect a client with a structured `DisconnectReason`.
    pub fn disconnect(&self, client_id: ClientId, reason: DisconnectReason) {
        let handle = self.inner.clients.write().remove(&client_id);
        if let Some(handle) = handle {
            warn!("Disconnecting client {}: {}", client_id, reason);
            let pkt = Packet::from_payload(PacketPayload::Disconnect(
                Disconnect::from_reason(&reason),
            ));
            let _ = handle.sender.try_send(pkt);
        }
    }

    /// Current number of connected clients.
    pub fn connected_count(&self) -> usize {
        self.inner.clients.read().len()
    }

    /// Signal all accept loops and connection tasks to shut down.
    pub fn shutdown(&self) {
        let _ = self.inner.shutdown_tx.send(());
        self.inner.clients.write().clear();
    }
}
