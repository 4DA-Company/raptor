#[async_trait]
impl SessionHandler for RaptorSpHandler {
    // 1. Socket connected (before signin completes)
    async fn on_connected(&self, timestamp: u128) {
        println!("[tdpnet-sp] connected at {timestamp}");
        // -> Put custom pre-signin / connection metric code here
    }

    // 2. Protocol, JSON, or send/receive errors
    async fn on_error(&self, err: String) {
        eprintln!("[tdpnet-sp] error: {err}");
        // -> Put custom error logging, alerting, or retry code here
    }

    // 3. Transport failure or remote close
    async fn on_connection_error(&self, err: String) {
        eprintln!("[tdpnet-sp] connection error: {err}");
        // -> Put custom reconnect / backoff loop trigger here
    }

    // 4. TDPnet session opened by the server
    async fn on_open(&self, data: Value) {
        println!("[tdpnet-sp] open: {data}");
        // -> Put custom session-open logic here
    }

    // 5. Signin accepted (SP is now live on TDPnet)
    async fn on_granted(&self, data: Value) {
        println!("[tdpnet-sp] granted: {data}");
        // -> Put custom post-auth setup, peer discovery, or ad broadcast here
    }

    // 6. Signin rejected
    async fn on_denied(&self, data: Value) {
        eprintln!("[tdpnet-sp] denied: {data}");
        // -> Put custom credential rejection / shutdown logic here
    }

    // 7. Incoming request (`subject: "request:<id>"`)
    async fn on_request(&self, id: String, mut packet: Packet) {
        let from = packet.peering.from.clone();
        let data: Value = match serde_json::from_str(&packet.transformer.data) {
            Ok(v) => v,
            Err(e) => {
                self.send_error_retry(&from, &id, e.to_string());
                return;
            }
        };

        match id.as_str() {
            "start" => {
                let pid = data.get("pipeline_id").and_then(|v| v.as_u64()).unwrap_or(0);
                let input = match data.get("data") {
                    Some(Value::Number(n)) => RaptorPacket::Int(n.as_i64().unwrap_or(0) as i128),
                    Some(Value::String(s)) => RaptorPacket::Text(s.clone()),
                    Some(Value::Bool(b)) => RaptorPacket::Bool(*b),
                    _ => RaptorPacket::Empty,
                };

                let session = self.session.get().cloned();
                let resp_id = id.clone();

                let _ = self.daemon.dispatch_event(
                    pid,
                    input,
                    Priority::Normal,
                    Some(Box::new(move |res: Result<Vec<FlowEvent>, PipeError>| {
                        if let Some(sess) = session {
                            let payload = match res {
                                Ok(events) => json!({
                                    "status": "ok",
                                    "result": events.last().map(|e| format!("{:?}", e.data)),
                                }),
                                Err(e) => json!({ "status": "error", "message": e.to_string() }),
                            };
                            let _ = sess.response(&mut packet, &resp_id, &payload);
                        }
                    })),
                );
            }
            // -> Add more request IDs here (e.g. "list", "stop", "telemetry")
            _ => {}
        }
    }

    // 8. Incoming response (`subject: "response:<id>"`)
    async fn on_response(&self, id: String, packet: Packet) {
        match serde_json::from_str::<Value>(&packet.transformer.data) {
            Ok(data) => {
                println!("[tdpnet-sp] response '{id}': {data}");
                // -> Handle responses to outbound requests you sent via session.request(...)
            }
            Err(e) => {
                self.send_error_retry(&packet.peering.from, &id, e.to_string());
            }
        }
    }

    // 9. Incoming event (`subject: "event:<id>"`)
    async fn on_event(&self, id: String, packet: Packet) {
        match serde_json::from_str::<Value>(&packet.transformer.data) {
            Ok(data) => {
                println!("[tdpnet-sp] event '{id}': {data}");
                // -> Handle peer notifications sent via session.notify(...)
            }
            Err(e) => {
                self.send_error_retry(&packet.peering.from, &id, e.to_string());
            }
        }
    }
}