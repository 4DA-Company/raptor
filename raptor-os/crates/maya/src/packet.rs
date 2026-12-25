use serde::Deserialize;
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum PacketError {
    #[error("Malformed packet string: {0}")]
    Malformed(String),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Parse int error: {0}")]
    ParseInt(#[from] std::num::ParseIntError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitVector {
    pub path: Vec<u8>,
}

impl BitVector {
    pub fn new(hex_str: &str) -> Self {
        let padded = if hex_str.len() % 2 != 0 {
            format!("0{}", hex_str)
        } else {
            hex_str.to_string()
        };

        let mut buf = Vec::with_capacity(padded.len() / 2);
        for i in (0..padded.len()).step_by(2) {
            if let Ok(byte) = u8::from_str_radix(&padded[i..i + 2], 16) {
                buf.push(byte);
            }
        }
        Self { path: buf }
    }

    pub fn marked(&self, index: usize) -> bool {
        let byte_index = index / 8;
        let bit_index = 7 - (index % 8);
        if byte_index >= self.path.len() {
            return false;
        }
        (self.path[byte_index] & (1 << bit_index)) != 0
    }

    pub fn mark(&mut self, index: usize) {
        let byte_index = index / 8;
        let bit_index = 7 - (index % 8);
        if byte_index >= self.path.len() {
            self.path.resize(byte_index + 1, 0);
        }
        self.path[byte_index] |= 1 << bit_index;
    }

    pub fn to_binary_string(&self) -> String {
        self.path
            .iter()
            .map(|b| format!("{:08b}", b))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

impl fmt::Display for BitVector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for byte in &self.path {
            write!(f, "{:02X}", byte)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Channel {
    pub path: BitVector,
    pub layer: i32,
    pub signal: i32,
}

impl Channel {
    pub fn new(path: &str, layer: i32, signal: i32) -> Self {
        Self {
            path: BitVector::new(path),
            layer,
            signal,
        }
    }

    pub fn marked(&self, id: usize) -> bool {
        self.path.marked(id)
    }

    pub fn mark(&mut self, id: usize) {
        self.path.mark(id);
    }

    pub fn above(&self, layer: i32) -> bool {
        self.layer > layer
    }

    pub fn from_str_part(data: &str) -> Result<Self, PacketError> {
        let parts: Vec<&str> = data.split('|').collect();
        if parts.len() < 3 {
            return Err(PacketError::Malformed("Invalid Channel".into()));
        }
        // Note: Matches original JS behavior where pathStr was parsed before passing to BitVector
        let path_num: u64 = parts[0].parse().unwrap_or(0);
        Ok(Self::new(
            &path_num.to_string(),
            parts[1].parse()?,
            parts[2].parse()?,
        ))
    }
}

impl fmt::Display for Channel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}|{}|{}", self.path, self.layer, self.signal)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub age: i32,
    pub health: String,
}

impl Status {
    pub fn new(age: i32, health: impl Into<String>) -> Self {
        Self {
            age,
            health: health.into(),
        }
    }

    pub fn too_old(&self, max: i32) -> bool {
        self.age > max
    }

    pub fn ill(&self, pattern: &str) -> bool {
        self.health != pattern
    }

    pub fn get_older(&mut self, inc: i32) {
        self.age += inc;
    }

    pub fn from_str_part(data: &str) -> Result<Self, PacketError> {
        let parts: Vec<&str> = data.split('|').collect();
        if parts.len() < 2 {
            return Err(PacketError::Malformed("Invalid Status".into()));
        }
        Ok(Self::new(parts[0].parse()?, parts[1]))
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}|{}", self.age, self.health)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Peering {
    #[serde(default = "current_micros")]
    pub timestamp: u128,
    pub from: String,
    pub to: String,
    pub subject: String,
}

fn current_micros() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_micros()
}

impl Peering {
    pub fn new(from: impl Into<String>, to: impl Into<String>, subject: impl Into<String>) -> Self {
        Self {
            timestamp: current_micros(),
            from: from.into(),
            to: to.into(),
            subject: subject.into(),
        }
    }

    pub fn with_timestamp(
        from: impl Into<String>,
        to: impl Into<String>,
        subject: impl Into<String>,
        timestamp: u128,
    ) -> Self {
        Self {
            timestamp,
            from: from.into(),
            to: to.into(),
            subject: subject.into(),
        }
    }

    pub fn from_str_part(data: &str) -> Result<Self, PacketError> {
        let parts: Vec<&str> = data.split(' ').collect();
        if parts.len() < 4 {
            return Err(PacketError::Malformed("Invalid Peering".into()));
        }
        Ok(Self::with_timestamp(
            parts[1],
            parts[2],
            parts[3],
            parts[0].parse()?,
        ))
    }
}

impl fmt::Display for Peering {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {} {} {}",
            self.timestamp, self.from, self.to, self.subject
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transformer {
    pub pointer: usize,
    pub operators: Vec<i8>,
    pub data: String,
}

impl Transformer {
    pub fn new(pointer: usize, operators: Vec<i8>, data: impl Into<String>) -> Self {
        Self {
            pointer,
            operators,
            data: data.into(),
        }
    }

    pub fn shift(&mut self, delta: isize) -> usize {
        let p = self.pointer as isize + delta;
        if p >= 0 && (p as usize) < self.operators.len() {
            self.pointer = p as usize;
        }
        self.pointer
    }

    pub fn apply(&mut self) {
        self.shift(1);
    }

    pub fn from_lines(lines: &[&str]) -> Result<Self, PacketError> {
        if lines.is_empty() {
            return Err(PacketError::Malformed("Empty Transformer".into()));
        }
        let meta_parts: Vec<&str> = lines[0].split('|').collect();
        if meta_parts.len() < 2 {
            return Err(PacketError::Malformed("Invalid Transformer meta".into()));
        }
        let pointer: usize = meta_parts[0].parse()?;
        let operators: Vec<i8> = meta_parts[1]
            .split(',')
            .filter(|s| !s.is_empty())
            .map(|s| s.parse::<i8>())
            .collect::<Result<_, _>>()?;

        let data = lines[1..].join("\n");
        Ok(Self::new(pointer, operators, data))
    }
}

impl fmt::Display for Transformer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ops: Vec<String> = self.operators.iter().map(|op| op.to_string()).collect();
        write!(f, "{}|{}\n{}", self.pointer, ops.join(","), self.data)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    pub channel: Channel,
    pub status: Status,
    pub peering: Peering,
    pub transformer: Transformer,
    pub separator: String,
}

#[derive(Deserialize)]
struct SpPayload {
    channel: String,
    peering: Peering,
    transformer: String,
}

impl Packet {
    pub fn new(
        channel: Channel,
        status: Status,
        peering: Peering,
        transformer: Transformer,
    ) -> Self {
        Self {
            channel,
            status,
            peering,
            transformer,
            separator: "\n".to_string(),
        }
    }

    pub fn from_str_with_sep(data: &str, separator: &str) -> Result<Self, PacketError> {
        let parts: Vec<&str> = data.split(separator).collect();
        if parts.len() < 4 {
            return Err(PacketError::Malformed("Not enough packet parts".into()));
        }
        Ok(Self::new(
            Channel::from_str_part(parts[0])?,
            Status::from_str_part(parts[1])?,
            Peering::from_str_part(parts[2])?,
            Transformer::from_lines(&parts[3..])?,
        ))
    }

    pub fn from_sp(json_str: &str) -> Result<Self, PacketError> {
        let sp: SpPayload = serde_json::from_str(json_str)?;
        let lines: Vec<&str> = sp.transformer.split('\n').collect();
        Ok(Self::new(
            Channel::from_str_part(&sp.channel)?,
            Status::from_str_part("0|0000")?,
            sp.peering,
            Transformer::from_lines(&lines)?,
        ))
    }
}

impl fmt::Display for Packet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}{}{}{}{}{}{}",
            self.channel,
            self.separator,
            self.status,
            self.separator,
            self.peering,
            self.separator,
            self.transformer
        )
    }
}