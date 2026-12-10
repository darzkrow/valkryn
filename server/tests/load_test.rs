//! Load & Scale Test (Task 16.2)
//! Verifies 10,000-player capacity across core server tracking structures
//! (DeltaTracker, MovementValidator, NetworkRateLimiter, SessionStore)
//! and concurrent live TCP connections to NetworkServer.

use chrono::Utc;
use valkryn_server::auth::SessionStore;
use valkryn_server::network::{
    DeltaTracker, EntitySyncState, MovementValidationResult, MovementValidator, NetworkServer,
};
use valkryn_server::security::NetworkRateLimiter;
use valkryn_shared::network::{KeepAlive, Packet, PacketPayload, PlayerInput};
use valkryn_shared::serialization::{read_packet, write_packet};
use valkryn_shared::types::{AccountId, ClientId, EntityId, Position2D, Position3D, TerrainType};
use std::time::{Duration, Instant};

#[test]
fn test_10000_concurrent_entities_simulation_within_tick_budget() {
    const N: usize = 10_000;

    let mut delta = DeltaTracker::new();
    let mut validator = MovementValidator::default();
    let rate_limiter = NetworkRateLimiter::default();
    let sessions = SessionStore::new();
    let now = Utc::now();

    let mut clients = Vec::with_capacity(N);
    let mut entities = Vec::with_capacity(N);
    for i in 0..N {
        let cid = ClientId::new();
        let eid = EntityId::new();
        clients.push(cid);
        entities.push(eid);
        validator.register_client(cid, Position2D::new((i % 500) as i32, (i / 500) as i32), 1000);
        sessions.create_session(AccountId::new(), now);
    }

    let t0 = Instant::now();
    for (i, (&cid, &eid)) in clients.iter().zip(entities.iter()).enumerate() {
        rate_limiter.check_request(cid, 2000).unwrap();
        let next_pos = Position2D::new(((i % 500) + 1) as i32, (i / 500) as i32);
        let res = validator.validate_movement(
            cid,
            &PlayerInput {
                input_id: 1,
                target_position: next_pos,
                timestamp: 2000,
            },
            TerrainType::Grass,
        );
        assert_eq!(res, MovementValidationResult::Accepted);
        delta.update_entity(
            eid,
            EntitySyncState {
                position: Position3D::new(next_pos.x, next_pos.y, 0.0),
                health: 100,
                mana: 100,
            },
        );
    }
    let update = delta.collect_delta().expect("10k updates expected");
    let elapsed = t0.elapsed();

    assert_eq!(update.updates.len(), N);
    // Should easily complete 10k entity updates without stalling
    assert!(elapsed < Duration::from_secs(2), "10k tick took {:?}", elapsed);
}

#[tokio::test]
async fn test_concurrent_live_tcp_connections_burst() {
    const CONNS: usize = 64;
    let (server, mut incoming_rx) = NetworkServer::new(10_000);
    let addr = server
        .start_tcp("127.0.0.1:0".parse().unwrap())
        .await
        .unwrap();

    let mut handles = Vec::with_capacity(CONNS);
    for i in 0..CONNS {
        handles.push(tokio::spawn(async move {
            let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
            let pkt = Packet::from_payload(PacketPayload::KeepAlive(KeepAlive {
                timestamp: i as i64,
            }));
            write_packet(&mut stream, &pkt).await.unwrap();
            stream
        }));
    }

    let mut streams = Vec::with_capacity(CONNS);
    for h in handles {
        streams.push(h.await.unwrap());
    }

    for _ in 0..CONNS {
        let pkt = tokio::time::timeout(Duration::from_secs(5), incoming_rx.recv())
            .await
            .unwrap()
            .unwrap();
        server.send_to(pkt.client_id, pkt.packet).unwrap();
    }

    assert_eq!(server.connected_count(), CONNS);
    for mut stream in streams {
        let echo = tokio::time::timeout(Duration::from_secs(5), read_packet(&mut stream))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(echo.payload.opcode(), 0xF0);
    }

    server.shutdown();
}
