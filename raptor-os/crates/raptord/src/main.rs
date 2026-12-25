use raptor_engine::Pipe;
use raptor_ir::{Contract, Link, Node, PipelineIr, IFACE_NUMBER, IFACE_STRING};
use raptor_pipes::trex::TRexUPipe;
use raptor_pipes::{IntAdd, IntMul};
use raptord::net::{run_udp_server, run_ws_server};
use raptord::RaptorDaemon;
use std::collections::HashMap;
use std::sync::Arc;

use raptord::config::AppConfig;
use raptord::sp::RaptorSpHandler;

// Inside #[tokio::main] async fn main(), after `let daemon = Arc::new(daemon);`:
let sp_config = AppConfig::default();
let sp_handler = RaptorSpHandler::new(sp_config, Arc::clone(&daemon));
let sp_task = tokio::spawn(async move {
    if let Err(e) = sp_handler.connect().await {
        eprintln!("[tdpnet-sp] connect error: {e}");
    }
});

use raptord::net::{
    run_udp_server, run_udp_telemetry_server, run_ws_server, run_ws_telemetry_server,
};

#[tokio::main]
async fn main() {
    let mut daemon = RaptorDaemon::new(2);

    // Pipeline 1: (x + 3) * 2
    let ir_math = PipelineIr {
        nodes: vec![
            Node {
                id: 1,
                pipe_type: 1000,
                contract: Contract::new(vec![IFACE_NUMBER], vec![IFACE_NUMBER]),
                routes: vec![],
            },
            Node {
                id: 2,
                pipe_type: 1001,
                contract: Contract::new(vec![IFACE_NUMBER], vec![IFACE_NUMBER]),
                routes: vec![],
            },
        ],
        links: vec![Link {
            source: 1,
            target: 2,
        }],
        entry_node: 1,
        max_steps: 64,
    };

    daemon
        .buffer
        .register(
            1,
            ir_math,
            Arc::new(|| {
                let mut map: HashMap<u32, Box<dyn Pipe>> = HashMap::new();
                map.insert(1, Box::new(IntAdd(3)));
                map.insert(2, Box::new(IntMul(2)));
                map
            }),
        )
        .expect("math pipeline failed verification");

    // Pipeline 2: TRexU VM
    let ir_trex = PipelineIr {
        nodes: vec![Node {
            id: 10,
            pipe_type: 1500,
            contract: Contract::new(vec![IFACE_STRING], vec![IFACE_NUMBER]),
            routes: vec![],
        }],
        links: vec![],
        entry_node: 10,
        max_steps: 16,
    };

    daemon
        .buffer
        .register(
            2,
            ir_trex,
            Arc::new(|| {
                let mut map: HashMap<u32, Box<dyn Pipe>> = HashMap::new();
                map.insert(10, Box::new(TRexUPipe::default()));
                map
            }),
        )
        .expect("trex pipeline failed verification");

    let daemon = Arc::new(daemon);
    let ws_daemon = Arc::clone(&daemon);
    let udp_daemon = Arc::clone(&daemon);

    let tel_udp_daemon = Arc::clone(&daemon);
    let tel_ws_daemon = Arc::clone(&daemon);
    let rated_watts = 65u64;

    let tel_udp_task = tokio::spawn(async move {
        if let Err(e) = run_udp_telemetry_server("0.0.0.0:9002", tel_udp_daemon, rated_watts).await {
            eprintln!("[raptord] UDP telemetry error: {e}");
        }
    });

    let tel_ws_task = tokio::spawn(async move {
        if let Err(e) = run_ws_telemetry_server("0.0.0.0:9003", tel_ws_daemon, rated_watts).await {
            eprintln!("[raptord] WS telemetry error: {e}");
        }
    });

    let ws_task = tokio::spawn(async move {
        if let Err(e) = run_ws_server("0.0.0.0:9000", ws_daemon).await {
            eprintln!("[raptord] WS server error: {e}");
        }
    });

    let udp_task = tokio::spawn(async move {
        if let Err(e) = run_udp_server("0.0.0.0:9001", udp_daemon).await {
            eprintln!("[raptord] UDP server error: {e}");
        }
    });

    let _ = tokio::join!(ws_task, udp_task, tel_udp_task, tel_ws_task, sp_task);

}