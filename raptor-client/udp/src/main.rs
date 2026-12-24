use std::net::UdpSocket;

fn main() -> std::io::Result<()> {
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    let target = "127.0.0.1:9001";

    // Wire format: [pipeline_id: u64 BE][priority: u8][UTF-8 payload]
    let pipeline_id: u64 = 2; // TRexU pipeline
    let priority: u8 = 3;     // Critical
    let payload = b"0|1.3.1|<count:2,count:1,count:1>|0";

    let mut pkt = Vec::with_capacity(9 + payload.len());
    pkt.extend_from_slice(&pipeline_id.to_be_bytes());
    pkt.push(priority);
    pkt.extend_from_slice(payload);

    socket.send_to(&pkt, target)?;

    let mut buf = [0u8; 4096];
    let (len, _) = socket.recv_from(&mut buf)?;
    println!("<- {}", String::from_utf8_lossy(&buf[..len]));
    Ok(())
}