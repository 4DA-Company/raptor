use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use tokio_tungstenite::{connect_async, tungstenite::Message};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Point to your QEMU port-forward (e.g. 127.0.0.1:9000) or bare-metal Raptor OS IP
    let url = "ws://127.0.0.1:9000";
    let (ws_stream, _) = connect_async(url).await?;
    println!("Connected to Raptor OS at {url}");

    let (mut write, mut read) = ws_stream.split();

    // Example 1: Trigger Pipeline 2 (TRexU VM) with a compact Trailer payload
    let start_msg = json!({
        "type": "start",
        "pipeline_id": 2,
        "priority": "critical",
        "data": "0|1.3.1|<count:2,count:1,count:1>|0"
    });
    write.send(Message::Text(start_msg.to_string())).await?;

    // Stream incoming `started`, `flow`, `states`, or `stopped` frames from raptord
    while let Some(msg) = read.next().await {
        match msg? {
            Message::Text(text) => {
                println!("<- {text}");
                // Parse at the edge only if your client needs structured inspection
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) {
                    if val.get("type").and_then(|v| v.as_str()) == Some("stopped") {
                        break;
                    }
                }
            }
            Message::Close(_) => {
                println!("Connection closed by Raptor OS.");
                break;
            }
            _ => {}
        }
    }

    Ok(())
}