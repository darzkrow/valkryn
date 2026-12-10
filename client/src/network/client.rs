//! Network Client / Cliente de Red
//! ==================================
//! Async TCP and WebSocket client with automatic Keep-Alive heartbeat.
//! See Requirements: 2.8, 2.9

use futures_util::{SinkExt, StreamExt};
use valkryn_shared::errors::NetworkError;
use valkryn_shared::network::{Disconnect, DisconnectReason, KeepAlive, Packet, PacketPayload};
use valkryn_shared::serialization::{
    deserialize_packet, read_packet, serialize_packet, write_packet, MAX_PACKET_SIZE,
};
use valkryn_shared::utils::current_timestamp_millis;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::sync::{broadcast, mpsc};
use tokio_tungstenite::tungstenite::Message;
use tracing::{debug, warn};

/// Default keep-alive heartbeat interval (30 seconds)
pub const DEFAULT_KEEPALIVE_INTERVAL: Duration = Duration::from_secs(30);

/// Async client connection to the game server (TCP or WebSocket).
pub struct NetworkClient {
    out_tx: mpsc::Sender<Packet>,
    in_rx: mpsc::Receiver<Packet>,
    connected: Arc<AtomicBool>,
    shutdown_tx: broadcast::Sender<()>,
}

impl NetworkClient {
    /// Connect to the game server over framed TCP using the default 30s keep-alive.
    pub async fn connect_tcp(addr: &str) -> Result<Self, NetworkError> {
        Self::connect_tcp_with_keepalive(addr, DEFAULT_KEEPALIVE_INTERVAL).await
    }

    /// Connect to the game server over framed TCP with a custom keep-alive interval.
    pub async fn connect_tcp_with_keepalive(
        addr: &str,
        keepalive_interval: Duration,
    ) -> Result<Self, NetworkError> {
        let stream = TcpStream::connect(addr)
            .await
            .map_err(|e| NetworkError::ConnectionRefused(e.to_string()))?;
        let _ = stream.set_nodelay(true);

        let (mut reader, mut writer) = stream.into_split();
        let (out_tx, mut out_rx) = mpsc::channel::<Packet>(256);
        let (in_tx, in_rx) = mpsc::channel::<Packet>(256);
        let (shutdown_tx, _) = broadcast::channel::<()>(8);
        let connected = Arc::new(AtomicBool::new(true));

        let mut writer_shutdown = shutdown_tx.subscribe();
        let writer_connected = Arc::clone(&connected);
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = writer_shutdown.recv() => break,
                    pkt = out_rx.recv() => {
                        match pkt {
                            Some(packet) => {
                                if write_packet(&mut writer, &packet).await.is_err() {
                                    writer_connected.store(false, Ordering::SeqCst);
                                    break;
                                }
                            }
                            None => break,
                        }
                    }
                }
            }
        });

        let mut reader_shutdown = shutdown_tx.subscribe();
        let reader_connected = Arc::clone(&connected);
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = reader_shutdown.recv() => break,
                    res = read_packet(&mut reader) => {
                        match res {
                            Ok(packet) => {
                                let is_disconnect = matches!(packet.payload, PacketPayload::Disconnect(_));
                                if in_tx.send(packet).await.is_err() || is_disconnect {
                                    reader_connected.store(false, Ordering::SeqCst);
                                    break;
                                }
                            }
                            Err(e) => {
                                debug!("Client TCP reader closed: {}", e);
                                reader_connected.store(false, Ordering::SeqCst);
                                break;
                            }
                        }
                    }
                }
            }
        });

        Self::spawn_keepalive(
            out_tx.clone(),
            Arc::clone(&connected),
            shutdown_tx.subscribe(),
            keepalive_interval,
        );

        Ok(Self {
            out_tx,
            in_rx,
            connected,
            shutdown_tx,
        })
    }

    /// Connect to the game server over WebSocket (`ws://...` or `wss://...`).
    pub async fn connect_websocket(url: &str) -> Result<Self, NetworkError> {
        Self::connect_websocket_with_keepalive(url, DEFAULT_KEEPALIVE_INTERVAL).await
    }

    /// Connect to the game server over WebSocket with a custom keep-alive interval.
    pub async fn connect_websocket_with_keepalive(
        url: &str,
        keepalive_interval: Duration,
    ) -> Result<Self, NetworkError> {
        let (ws_stream, _) = tokio_tungstenite::connect_async(url)
            .await
            .map_err(|e| NetworkError::ConnectionRefused(e.to_string()))?;

        let (mut ws_write, mut ws_read) = ws_stream.split();
        let (out_tx, mut out_rx) = mpsc::channel::<Packet>(256);
        let (in_tx, in_rx) = mpsc::channel::<Packet>(256);
        let (shutdown_tx, _) = broadcast::channel::<()>(8);
        let connected = Arc::new(AtomicBool::new(true));

        let mut writer_shutdown = shutdown_tx.subscribe();
        let writer_connected = Arc::clone(&connected);
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = writer_shutdown.recv() => break,
                    pkt = out_rx.recv() => {
                        match pkt {
                            Some(packet) => {
                                match serialize_packet(&packet) {
                                    Ok(bytes) => {
                                        if ws_write.send(Message::Binary(bytes)).await.is_err() {
                                            writer_connected.store(false, Ordering::SeqCst);
                                            break;
                                        }
                                    }
                                    Err(e) => warn!("WS packet serialize error: {}", e),
                                }
                            }
                            None => break,
                        }
                    }
                }
            }
            let _ = ws_write.close().await;
        });

        let mut reader_shutdown = shutdown_tx.subscribe();
        let reader_connected = Arc::clone(&connected);
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = reader_shutdown.recv() => break,
                    msg = ws_read.next() => {
                        match msg {
                            Some(Ok(Message::Binary(bytes))) => {
                                if bytes.len() <= MAX_PACKET_SIZE {
                                    if let Ok(packet) = deserialize_packet(&bytes) {
                                        let is_disconnect = matches!(packet.payload, PacketPayload::Disconnect(_));
                                        if in_tx.send(packet).await.is_err() || is_disconnect {
                                            reader_connected.store(false, Ordering::SeqCst);
                                            break;
                                        }
                                    }
                                }
                            }
                            Some(Ok(Message::Close(_))) | None => {
                                reader_connected.store(false, Ordering::SeqCst);
                                break;
                            }
                            Some(Ok(_)) => {}
                            Some(Err(_)) => {
                                reader_connected.store(false, Ordering::SeqCst);
                                break;
                            }
                        }
                    }
                }
            }
        });

        Self::spawn_keepalive(
            out_tx.clone(),
            Arc::clone(&connected),
            shutdown_tx.subscribe(),
            keepalive_interval,
        );

        Ok(Self {
            out_tx,
            in_rx,
            connected,
            shutdown_tx,
        })
    }

    fn spawn_keepalive(
        out_tx: mpsc::Sender<Packet>,
        connected: Arc<AtomicBool>,
        mut shutdown_rx: broadcast::Receiver<()>,
        keepalive_interval: Duration,
    ) {
        if keepalive_interval.is_zero() {
            return;
        }
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(keepalive_interval);
            // Skip immediate tick so caller doesn't get unsolicited packet at t=0 unless configured
            ticker.tick().await;
            loop {
                tokio::select! {
                    _ = shutdown_rx.recv() => break,
                    _ = ticker.tick() => {
                        if !connected.load(Ordering::SeqCst) {
                            break;
                        }
                        let pkt = Packet::from_payload(PacketPayload::KeepAlive(KeepAlive {
                            timestamp: current_timestamp_millis(),
                        }));
                        if out_tx.send(pkt).await.is_err() {
                            break;
                        }
                    }
                }
            }
        });
    }

    /// Queue a packet to be sent to the server.
    pub fn send(&self, packet: Packet) -> Result<(), NetworkError> {
        if !self.is_connected() {
            return Err(NetworkError::ConnectionClosed(
                "Client is disconnected".to_string(),
            ));
        }
        self.out_tx
            .try_send(packet)
            .map_err(|e| NetworkError::ConnectionClosed(e.to_string()))
    }

    /// Wait asynchronously for the next incoming packet from the server.
    pub async fn recv(&mut self) -> Option<Packet> {
        self.in_rx.recv().await
    }

    /// Non-blocking poll for an incoming packet.
    pub fn try_recv(&mut self) -> Option<Packet> {
        self.in_rx.try_recv().ok()
    }

    /// Returns `true` if the connection is still active.
    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::SeqCst)
    }

    /// Gracefully disconnect from the server.
    pub fn disconnect(&mut self, reason: impl Into<String>) {
        if self.connected.swap(false, Ordering::SeqCst) {
            let pkt = Packet::from_payload(PacketPayload::Disconnect(Disconnect::from_reason(
                &DisconnectReason::Other(reason.into()),
            )));
            let _ = self.out_tx.try_send(pkt);
            let _ = self.shutdown_tx.send(());
        }
    }
}

impl Drop for NetworkClient {
    fn drop(&mut self) {
        self.connected.store(false, Ordering::SeqCst);
        let _ = self.shutdown_tx.send(());
    }
}
