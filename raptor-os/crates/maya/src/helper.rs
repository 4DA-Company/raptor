use crate::packet::{Channel, Packet, Peering, Status, Transformer};
use serde::Serialize;

#[derive(Serialize)]
struct AdPayload<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<&'a str>,
    description: &'a str,
}

pub struct Packeter;

impl Packeter {
    pub fn one_operator() -> Vec<i8> {
        vec![0]
    }

    pub fn create_ad(
        from: &str,
        to: Option<&str>,
        name: Option<&str>,
        description: &str,
        status: Option<&str>,
        subject: Option<&str>,
    ) -> String {
        let payload = AdPayload {
            name: name.unwrap_or(from),
            status,
            description,
        };
        let data = serde_json::to_string(&payload).unwrap_or_default();

        Self::create_signal(
            from,
            to.unwrap_or(""),
            &data,
            subject.unwrap_or("signin"),
            None,
            0,
        )
    }

    pub fn create_signal(
        from: &str,
        to: &str,
        data: &str,
        subject: &str,
        operators: Option<Vec<i8>>,
        pointer: usize,
    ) -> String {
        Packet::new(
            Channel::new("", 0, 1),
            Status::new(0, "0000"),
            Peering::new(from, to, subject),
            Transformer::new(pointer, operators.unwrap_or_else(Self::one_operator), data),
        )
        .to_string()
    }

    pub fn create_data(
        channel: Channel,
        status: Status,
        peering: Peering,
        transformer: Transformer,
    ) -> String {
        Packet::new(channel, status, peering, transformer).to_string()
    }
}