use crate::helper::Packeter;
use crate::packet::{Packet, Peering};
use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, DigitallySignedStruct, SignatureScheme};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async_tls_with_config, tungstenite::Message, Connector};

#[derive(Serialize, Deserialize)]
struct WireMessage {
    id: String,
    data: Value,
}

/// Event callback trait replacing JS subclass overrides
#[async_trait]
pub trait SessionHandler: Send + Sync + 'static {
    async fn on_connected(&self, _timestamp: u128) {}
    async fn on_error(&self, _err: String) {}
    async fn on_connection_error(&self, _err: String) {}
    async fn on_open(&self, _data: Value) {}
    async fn on_granted(&self, _data: Value) {}
    async fn on_denied(&self, _data: Value) {}
    async fn on_request(&self, _id: String, _packet: Packet) {}
    async fn on_response(&self, _id: String, _packet: Packet) {}
    async fn on_event(&self, _id: String, _packet: Packet) {}
}

#[derive(Clone)]
pub struct StandardSession {
    tx: mpsc::UnboundedSender<String>,
}

impl StandardSession {
    /// Connects to the WebSocket host.
    /// Equivalent to `rejectUnauthorized: false` in Node.js `ws`.
    pub async fn connect<H: SessionHandler>(
        host: &str,
        handler: Arc<H>,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let provider = rustls::crypto::aws_lc_rs::default_provider();
        let tls_config = ClientConfig::builder_with_provider(provider.into())
            .with_safe_default_protocol_versions()
            .map_err(|error| -> Box<dyn std::error::Error + Send + Sync> { Box::new(error) })?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(NoCertificateVerification))
            .with_no_client_auth();

        let connector = Connector::Rustls(Arc::new(tls_config));

        let (ws_stream, _) = match connect_async_tls_with_config(host, None, false, Some(connector)).await {
            Ok(res) => res,
            Err(e) => {
                handler.on_error(e.to_string()).await;
                handler.on_connection_error(e.to_string()).await;
                return Err(Box::new(e));
            }
        };

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        handler.on_connected(now).await;

        let (mut write, mut read) = ws_stream.split();
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();

        // Outgoing message loop
        let err_handler = handler.clone();
        tokio::spawn(async move {
            while let Some(msg) = rx.recv().await {
                if let Err(e) = write.send(Message::Text(msg)).await {
                    err_handler.on_error(e.to_string()).await;
                    break;
                }
            }
        });

        // Incoming message loop
        tokio::spawn(async move {
            while let Some(msg_result) = read.next().await {
                match msg_result {
                    Ok(Message::Text(text)) => {
                        match serde_json::from_str::<WireMessage>(&text) {
                            Ok(m) => Self::handle_event(&handler, &m.id, m.data).await,
                            Err(e) => handler.on_error(e.to_string()).await,
                        }
                    }
                    Ok(Message::Close(_)) => {
                        handler.on_connection_error("Connection closed".into()).await;
                        break;
                    }
                    Err(e) => {
                        handler.on_error(e.to_string()).await;
                        handler.on_connection_error(e.to_string()).await;
                        break;
                    }
                    _ => {}
                }
            }
        });

        Ok(Self { tx })
    }

    async fn handle_event<H: SessionHandler>(handler: &Arc<H>, id: &str, data: Value) {
        match id {
            "error" => handler.on_error(data.to_string()).await,
            "open" => handler.on_open(data).await,
            "granted" => handler.on_granted(data).await,
            "denied" => handler.on_denied(data).await,
            "signal" | "data" => {
                if let Some(raw_packet) = data.as_str() {
                    if let Ok(packet) = Packet::from_str_with_sep(raw_packet, "\n") {
                        let mut parts = packet.peering.subject.splitn(2, ':');
                        let category = parts.next().unwrap_or("");
                        let subj_id = parts.next().unwrap_or("").to_string();

                        match category {
                            "request" => handler.on_request(subj_id, packet).await,
                            "response" => handler.on_response(subj_id, packet).await,
                            "event" => handler.on_event(subj_id, packet).await,
                            _ => {}
                        }
                    }
                }
            }
            _ => {}
        }
    }

    pub fn send(&self, id: &str, data: Value) -> Result<(), String> {
        let payload = serde_json::to_string(&WireMessage {
            id: id.to_string(),
            data,
        })
        .map_err(|e| e.to_string())?;

        self.tx
            .send(payload)
            .map_err(|_| "Socket is not open.".to_string())
    }

    pub fn signin(&self, data: Value) -> Result<(), String> {
        self.send("signin", data)
    }

    pub fn signoff(&self, data: Value) -> Result<(), String> {
        self.send("signoff", data)
    }

    pub fn send_data(&self, data: &str) -> Result<(), String> {
        self.send("data", Value::String(data.to_string()))
    }

    pub fn send_signal(&self, data: &str) -> Result<(), String> {
        self.send("signal", Value::String(data.to_string()))
    }

    pub fn request<T: Serialize>(&self, from: &str, to: &str, id: &str, data: &T) -> Result<(), String> {
        let json_data = serde_json::to_string(data).map_err(|e| e.to_string())?;
        let packet = Packeter::create_signal(
            from,
            to,
            &json_data,
            &format!("request:{}", id),
            None,
            0,
        );
        self.send_signal(&packet)
    }

    pub fn response<T: Serialize>(&self, packet: &mut Packet, id: &str, data: &T) -> Result<(), String> {
        packet.peering = Peering::new(
            &packet.peering.to,
            &packet.peering.from,
            format!("response:{}", id),
        );
        packet.transformer.data = serde_json::to_string(data).map_err(|e| e.to_string())?;
        packet.channel.signal = 0;
        self.send_data(&packet.to_string())
    }

    pub fn notify<T: Serialize>(&self, from: &str, to: &str, id: &str, data: &T) -> Result<(), String> {
        let json_data = serde_json::to_string(data).map_err(|e| e.to_string())?;
        let packet = Packeter::create_signal(
            from,
            to,
            &json_data,
            &format!("event:{}", id),
            None,
            0,
        );
        self.send_signal(&packet)
    }
}

/// Custom verifier to replicate Node's `rejectUnauthorized: false`
#[derive(Debug)]
struct NoCertificateVerification;

impl ServerCertVerifier for NoCertificateVerification {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        rustls::crypto::aws_lc_rs::default_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}