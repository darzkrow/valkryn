//! Integration tests for Client <-> Server TCP and WebSocket networking.

use valkryn_client::network::NetworkClient;
use valkryn_server::network::NetworkServer;
use valkryn_shared::network::{
    opcode, AuthRequest, DisconnectReason, KeepAlive, Packet, PacketPayload, PlayerInput,
};
use valkryn_shared::types::{Position2D, ZoneId};
use std::time::Duration;

#[tokio::test]
async fn test_tcp_client_server_roundtrip_and_keepalive() {
    let (server, mut incoming_rx) = NetworkServer::new(100);
    let addr = server
        .start_tcp("127.0.0.1:0".parse().unwrap())
        .await
        .expect("TCP server should bind");

    let mut client = NetworkClient::connect_tcp_with_keepalive(
        &addr.to_string(),
        Duration::from_millis(40),
    )
    .await
    .expect("TCP client should connect");

    assert!(client.is_connected());

    // Send AuthRequest and PlayerInput
    let auth_pkt = Packet::from_payload(PacketPayload::AuthRequest(AuthRequest {
        username: "player1".to_string(),
        password: "password123".to_string(),
        client_version: 1,
    }));
    client.send(auth_pkt).unwrap();

    let move_pkt = Packet::from_payload(PacketPayload::PlayerInput(PlayerInput {
        input_id: 1,
        target_position: Position2D::new(4, 5),
        timestamp: 1000,
    }));
    client.send(move_pkt).unwrap();

    let first = tokio::time::timeout(Duration::from_secs(2), incoming_rx.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(first.packet.opcode, opcode::AUTH_REQUEST);
    let client_id = first.client_id;

    let second = tokio::time::timeout(Duration::from_secs(2), incoming_rx.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(second.packet.opcode, opcode::PLAYER_INPUT);
    assert_eq!(server.connected_count(), 1);

    // Wait for automatic Keep-Alive (0xF0)
    let third = tokio::time::timeout(Duration::from_secs(2), incoming_rx.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(third.packet.opcode, opcode::KEEP_ALIVE);

    // Server -> Client zone broadcast
    let zone_id = ZoneId::new();
    server.set_client_zone(client_id, zone_id);
    let pong = Packet::from_payload(PacketPayload::KeepAlive(KeepAlive { timestamp: 777 }));
    server.broadcast_zone(zone_id, &pong);

    let received = tokio::time::timeout(Duration::from_secs(2), client.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(received.opcode, opcode::KEEP_ALIVE);

    // Disconnect cleanly
    client.disconnect("test complete");
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(server.connected_count(), 0);
    server.shutdown();
}

#[tokio::test]
async fn test_websocket_client_server_roundtrip_and_server_disconnect() {
    let (server, mut incoming_rx) = NetworkServer::new(100);
    let addr = server
        .start_websocket("127.0.0.1:0".parse().unwrap())
        .await
        .expect("WS server should bind");

    let ws_url = format!("ws://{}", addr);
    let mut client = NetworkClient::connect_websocket(&ws_url)
        .await
        .expect("WS client should connect");

    let pkt = Packet::from_payload(PacketPayload::PlayerInput(PlayerInput {
        input_id: 9,
        target_position: Position2D::new(10, 12),
        timestamp: 2000,
    }));
    client.send(pkt).unwrap();

    let incoming = tokio::time::timeout(Duration::from_secs(2), incoming_rx.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(incoming.packet.opcode, opcode::PLAYER_INPUT);
    assert_eq!(server.connected_count(), 1);

    // Server disconnects client (e.g., speed hack detection)
    server.disconnect(incoming.client_id, DisconnectReason::SpeedHackDetected);

    let disconnect_pkt = tokio::time::timeout(Duration::from_secs(2), client.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(disconnect_pkt.opcode, opcode::DISCONNECT);
    assert_eq!(server.connected_count(), 0);
    server.shutdown();
}
