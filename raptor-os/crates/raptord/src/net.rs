//! Edge networking for `raptord`:
//! - WebSocket server (`ws://0.0.0.0:9000`) for JSON-at-the-edge UI/client control.
//! - UDP server (`0.0.0.0:9001`) for zero-JSON, low-latency binary event ingress.

use crate::{PipelineId, Priority, RaptorDaemon};
use futures_util::{SinkExt, StreamExt};
use raptor_engine::{FlowEvent, Packet, PipeError};
use serde_json::json;
use std::sync::Arc;
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::mpsc;
use tokio_tungstenite::{accept_async, tungstenite::Message};

fn parse_priority_str(s: Option<&str>) -> Priority {
    match s.unwrap_or("normal") {
        "critical" => Priority::Critical,
        "high" => Priority::High,
        "low" => Priority::Low,
        _ => Priority::Normal,
    }
}

fn parse_priority_byte(b: u8) -> Priority {
    match b {
        3 => Priority::Critical,
        2 => Priority::High,
        0 => Priority::Low,
        _ => Priority::Normal,
    }
}

fn packet_to_edge_json(pkt: &Packet) -> serde_json::Value {
    match pkt {
        Packet::Int(v) => json!(v.to_string()),
        Packet::UInt(v) => json!(v),
        Packet::Text(s) => json!(s),
        Packet::Bool(b) => json!(b),
        Packet::Empty => json!(null),
        Packet::Bytes(b) => json!(b.len()),
        Packet::Matrix(m) => json!({ "rows": m.rows, "cols": m.cols }),
        Packet::Multivector(mv) => json!({ "p": mv.p, "q": mv.q, "r": mv.r }),
    }
}

// ---------------------------------------------------------------------------
// 1. WebSocket Server (JSON at the edge)
// ---------------------------------------------------------------------------

pub async fn run_ws_server(addr: &str, daemon: Arc<RaptorDaemon>) -> std::io::Result<()> {
    let listener = TcpListener::bind(addr).await?;
    println!("[raptord] WebSocket control plane listening on ws://{addr}");

    loop {
        let (stream, peer) = listener.accept().await?;
        let daemon_ref = Arc::clone(&daemon);
        tokio::spawn(async move {
            if let Err(e) = handle_ws_client(stream, daemon_ref).await {
                eprintln!("[raptord] WS client {peer} closed with error: {e}");
            }
        });
    }
}

async fn handle_ws_client(
    stream: TcpStream,
    daemon: Arc<RaptorDaemon>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let ws = accept_async(stream).await?;
    let (mut ws_tx, mut ws_rx) = ws.split();

    // Channel bridging synchronous EnginePool worker callbacks back to async WS writer
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<String>();

    let writer_task = tokio::spawn(async move {
        while let Some(frame) = out_rx.recv().await {
            if ws_tx.send(Message::Text(frame)).await.is_err() {
                break;
            }
        }
    });

    while let Some(msg) = ws_rx.next().await {
        let Message::Text(raw) = msg? else { continue };
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
            let _ = out_tx.send(json!({ "type": "error", "message": "invalid JSON" }).to_string());
            continue;
        };

        match val.get("type").and_then(|v| v.as_str()) {
            Some("list") => {
                let ids = daemon.buffer.list_ids();
                let _ = out_tx.send(json!({ "type": "list", "pipelines": ids }).to_string());
            }
            Some("start") => {
                let pid = val.get("pipeline_id").and_then(|v| v.as_u64()).unwrap_or(0);
                let prio = parse_priority_str(val.get("priority").and_then(|v| v.as_str()));
                let input = match val.get("data") {
                    Some(serde_json::Value::Number(n)) => {
                        Packet::Int(n.as_i64().unwrap_or(0) as i128)
                    }
                    Some(serde_json::Value::String(s)) => Packet::Text(s.clone()),
                    Some(serde_json::Value::Bool(b)) => Packet::Bool(*b),
                    _ => Packet::Empty,
                };

                let _ = out_tx.send(json!({ "type": "started", "pipeline_id": pid }).to_string());
                let tx_cb = out_tx.clone();

                let dispatch_res = daemon.dispatch_event(
                    pid,
                    input,
                    prio,
                    Some(Box::new(move |res: Result<Vec<FlowEvent>, PipeError>| {
                        match res {
                            Ok(events) => {
                                for ev in events {
                                    let frame = json!({
                                        "type": "flow",
                                        "prev": ev.prev,
                                        "current": ev.current,
                                        "data": packet_to_edge_json(&ev.data),
                                    });
                                    let _ = tx_cb.send(frame.to_string());
                                }
                                let _ = tx_cb.send(
                                    json!({ "type": "stopped", "pipeline_id": pid }).to_string(),
                                );
                            }
                            Err(e) => {
                                let _ = tx_cb.send(
                                    json!({ "type": "error", "message": e.to_string() })
                                        .to_string(),
                                );
                            }
                        }
                    })),
                );

                if let Err(e) = dispatch_res {
                    let _ = out_tx
                        .send(json!({ "type": "error", "message": e.to_string() }).to_string());
                }
            }
            _ => {
                let _ = out_tx
                    .send(json!({ "type": "error", "message": "unsupported frame type" }).to_string());
            }
        }
    }

    drop(out_tx);
    let _ = writer_task.await;
    Ok(())
}

// ---------------------------------------------------------------------------
// 2. UDP Server (Zero-JSON, Raw Compact Binary Ingress)
// ---------------------------------------------------------------------------
// Datagram wire format:
//   bytes [0..8]  : pipeline_id (u64 big-endian)
//   byte  [8]     : priority (0=Low, 1=Normal, 2=High, 3=Critical)
//   bytes [9..]   : UTF-8 payload (parsed as Packet::Int if valid i128, else Packet::Text)
//
// Reply datagram (sent back to sender):
//   "OK:<debug_result>" or "ERR:<message>"

pub async fn run_udp_server(addr: &str, daemon: Arc<RaptorDaemon>) -> std::io::Result<()> {
    let socket = Arc::new(UdpSocket::bind(addr).await?);
    println!("[raptord] UDP fast-path listening on udp://{addr}");

    let mut buf = vec![0u8; 65_507];
    loop {
        let (len, peer) = socket.recv_from(&mut buf).await?;
        if len < 9 {
            let _ = socket.send_to(b"ERR:short_datagram", peer).await;
            continue;
        }

        let pid: PipelineId = u64::from_be_bytes(buf[0..8].try_into().unwrap());
        let prio = parse_priority_byte(buf[8]);
        let payload = &buf[9..len];

        let input = match std::str::from_utf8(payload) {
            Ok(s) => match s.trim().parse::<i128>() {
                Ok(n) => Packet::Int(n),
                Err(_) => Packet::Text(s.to_string()),
            },
            Err(_) => Packet::Bytes(payload.to_vec()),
        };

        let sock_reply = Arc::clone(&socket);
        let rt_handle = tokio::runtime::Handle::current();

        let dispatch_res = daemon.dispatch_event(
            pid,
            input,
            prio,
            Some(Box::new(move |res: Result<Vec<FlowEvent>, PipeError>| {
                let reply = match res {
                    Ok(events) => match events.last() {
                        Some(last) => format!("OK:{:?}", last.data),
                        None => "OK:Empty".to_string(),
                    },
                    Err(e) => format!("ERR:{e}"),
                };
                rt_handle.spawn(async move {
                    let _ = sock_reply.send_to(reply.as_bytes(), peer).await;
                });
            })),
        );

        if let Err(e) = dispatch_res {
            let msg = format!("ERR:{e}");
            let _ = socket.send_to(msg.as_bytes(), peer).await;
        }
    }
}


use crate::telemetry::TelemetryEngine;

// ---------------------------------------------------------------------------
// 3. UDP Telemetry Server (`udp://0.0.0.0:9002`)
// ---------------------------------------------------------------------------
// Same request wire format as `run_udp_server`:
//   bytes [0..8]  : pipeline_id (u64 big-endian)
//   byte  [8]     : priority (0=Low, 1=Normal, 2=High, 3=Critical)
//   bytes [9..]   : payload
//
// Reply datagram:
//   "TEL:pid=<id>;ns=<elapsed_ns>;uj=<energy_uj>;kwh=<energy_kwh:.12>;src=<src>;res=<last>"

pub async fn run_udp_telemetry_server(
    addr: &str,
    daemon: Arc<RaptorDaemon>,
    rated_watts: u64,
) -> std::io::Result<()> {
    let socket = Arc::new(UdpSocket::bind(addr).await?);
    println!("[raptord] UDP telemetry listening on udp://{addr}");

    let mut buf = vec![0u8; 65_507];
    loop {
        let (len, peer) = socket.recv_from(&mut buf).await?;
        if len < 9 {
            let _ = socket.send_to(b"ERR:short_datagram", peer).await;
            continue;
        }

        let pid: PipelineId = u64::from_be_bytes(buf[0..8].try_into().unwrap());
        let payload = &buf[9..len];

        let input = match std::str::from_utf8(payload) {
            Ok(s) => match s.trim().parse::<i128>() {
                Ok(n) => Packet::Int(n),
                Err(_) => Packet::Text(s.to_string()),
            },
            Err(_) => Packet::Bytes(payload.to_vec()),
        };

        let Some(compiled) = daemon.buffer.get(pid) else {
            let _ = socket.send_to(format!("ERR:unknown_pipeline:{pid}").as_bytes(), peer).await;
            continue;
        };

        let sock_reply = Arc::clone(&socket);
        tokio::task::spawn_blocking(move || {
            let pipes = (compiled.factory)();
            let mut t_engine = TelemetryEngine::new(pid, compiled.ir.clone(), pipes, rated_watts);
            let reply = match t_engine.run_measured(input) {
                Ok(rep) => {
                    let last = rep
                        .events
                        .last()
                        .map(|e| format!("{:?}", e.data))
                        .unwrap_or_else(|| "Empty".into());
                    format!(
                        "TEL:pid={};ns={};uj={};kwh={:.12};src={};res={last}",
                        rep.pipeline_id, rep.elapsed_ns, rep.energy_uj, rep.energy_kwh, rep.source
                    )
                }
                Err(e) => format!("ERR:{e}"),
            };
            let _ = tokio::runtime::Handle::current().block_on(async {
                sock_reply.send_to(reply.as_bytes(), peer).await
            });
        });
    }
}

// ---------------------------------------------------------------------------
// 4. WebSocket Telemetry Server (`ws://0.0.0.0:9003`)
// ---------------------------------------------------------------------------

pub async fn run_ws_telemetry_server(
    addr: &str,
    daemon: Arc<RaptorDaemon>,
    rated_watts: u64,
) -> std::io::Result<()> {
    let listener = TcpListener::bind(addr).await?;
    println!("[raptord] WebSocket telemetry listening on ws://{addr}");

    loop {
        let (stream, peer) = listener.accept().await?;
        let daemon_ref = Arc::clone(&daemon);
        tokio::spawn(async move {
            if let Err(e) = handle_ws_telemetry_client(stream, daemon_ref, rated_watts).await {
                eprintln!("[raptord] WS telemetry client {peer} closed with error: {e}");
            }
        });
    }
}

async fn handle_ws_telemetry_client(
    stream: TcpStream,
    daemon: Arc<RaptorDaemon>,
    rated_watts: u64,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let ws = accept_async(stream).await?;
    let (mut ws_tx, mut ws_rx) = ws.split();
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<String>();

    let writer_task = tokio::spawn(async move {
        while let Some(frame) = out_rx.recv().await {
            if ws_tx.send(Message::Text(frame)).await.is_err() {
                break;
            }
        }
    });

    while let Some(msg) = ws_rx.next().await {
        let Message::Text(raw) = msg? else { continue };
        let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
            let _ = out_tx.send(json!({ "type": "error", "message": "invalid JSON" }).to_string());
            continue;
        };

        if val.get("type").and_then(|v| v.as_str()) == Some("start") {
            let pid = val.get("pipeline_id").and_then(|v| v.as_u64()).unwrap_or(0);
            let input = match val.get("data") {
                Some(serde_json::Value::Number(n)) => Packet::Int(n.as_i64().unwrap_or(0) as i128),
                Some(serde_json::Value::String(s)) => Packet::Text(s.clone()),
                Some(serde_json::Value::Bool(b)) => Packet::Bool(*b),
                _ => Packet::Empty,
            };

            let Some(compiled) = daemon.buffer.get(pid) else {
                let _ = out_tx.send(json!({ "type": "error", "message": format!("unknown pipeline {pid}") }).to_string());
                continue;
            };

            let tx_cb = out_tx.clone();
            tokio::task::spawn_blocking(move || {
                let pipes = (compiled.factory)();
                let mut t_engine = TelemetryEngine::new(pid, compiled.ir.clone(), pipes, rated_watts);
                match t_engine.run_measured(input) {
                    Ok(rep) => {
                        for ev in &rep.events {
                            let _ = tx_cb.send(
                                json!({
                                    "type": "flow",
                                    "prev": ev.prev,
                                    "current": ev.current,
                                    "data": packet_to_edge_json(&ev.data),
                                })
                                .to_string(),
                            );
                        }
                        let _ = tx_cb.send(
                            json!({
                                "type": "telemetry",
                                "pipeline_id": rep.pipeline_id,
                                "elapsed_ns": rep.elapsed_ns,
                                "energy_uj": rep.energy_uj,
                                "energy_kwh": rep.energy_kwh,
                                "source": rep.source,
                            })
                            .to_string(),
                        );
                    }
                    Err(e) => {
                        let _ = tx_cb
                            .send(json!({ "type": "error", "message": e.to_string() }).to_string());
                    }
                }
            });
        }
    }

    drop(out_tx);
    let _ = writer_task.await;
    Ok(())
}