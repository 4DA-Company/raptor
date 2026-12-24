//! Arena-friendly Pipe trait, monadic composition (`PipeChain` / `PipeExt`),
//! and bounded BFS execution engine. Strictly whole-integer (NO floating point).

use raptor_ir::{NodeId, PipelineIr, StateKey};
use std::collections::{HashMap, VecDeque};
use thiserror::Error;

/// Exact integer matrix stored in row-major order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntMatrix {
    pub rows: usize,
    pub cols: usize,
    pub data: Vec<i128>,
}

/// Exact integer Clifford Algebra multivector in signature Cl(p, q, r).
/// Basis blades are indexed by bitmask `0..(1 << (p + q + r))`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliffordMv {
    pub p: u8,
    pub q: u8,
    pub r: u8,
    pub coeffs: Vec<i128>,
}

/// Strictly whole-integer packet representation for the hot path.
/// Zero floating-point types exist anywhere in Raptor OS pipelines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Packet {
    Int(i128),
    UInt(u64),
    Text(String),
    Matrix(IntMatrix),
    Multivector(CliffordMv),
    Bool(bool),
    Bytes(Vec<u8>),
    Empty,
}

#[derive(Debug, Error)]
pub enum PipeError {
    #[error("pipe execution error: {0}")]
    Execution(String),
    #[error("max_steps ({0}) exceeded — cycle guard triggered")]
    MaxStepsExceeded(usize),
}

/// Flow event streamed to `raptord` -> WebSocket UI (`{ prev, current, data }`).
#[derive(Debug, Clone)]
pub struct FlowEvent {
    pub prev: Option<NodeId>,
    pub current: NodeId,
    pub data: Packet,
}

pub trait Pipe: Send {
    /// Applies the pipe transformation and returns `(output_packet, optional_state_key)`.
    fn apply(&mut self, msg: Packet) -> Result<(Packet, Option<StateKey>), PipeError>;
}

/// Monadic composition of two pipes: `A >>= B`.
/// Short-circuits on `PipeError`; forwards `B`'s state key (or falls back to `A`'s).
pub struct PipeChain<A, B> {
    first: A,
    second: B,
}

impl<A: Pipe, B: Pipe> Pipe for PipeChain<A, B> {
    fn apply(&mut self, msg: Packet) -> Result<(Packet, Option<StateKey>), PipeError> {
        let (mid, state_a) = self.first.apply(msg)?;
        let (out, state_b) = self.second.apply(mid)?;
        Ok((out, state_b.or(state_a)))
    }
}

/// Ergonomic combinator trait for building composite pipes in Rust.
pub trait PipeExt: Pipe + Sized {
    fn then<B: Pipe>(self, next: B) -> PipeChain<Self, B> {
        PipeChain {
            first: self,
            second: next,
        }
    }
}

impl<T: Pipe + Sized> PipeExt for T {}

pub struct Engine {
    ir: PipelineIr,
    links_by_source: HashMap<NodeId, Vec<NodeId>>,
    pipes: HashMap<NodeId, Box<dyn Pipe>>,
}

impl Engine {
    pub fn new(ir: PipelineIr, pipes: HashMap<NodeId, Box<dyn Pipe>>) -> Self {
        let mut links_by_source: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
        for link in &ir.links {
            links_by_source
                .entry(link.source)
                .or_default()
                .push(link.target);
        }
        Self {
            ir,
            links_by_source,
            pipes,
        }
    }

    /// Resolves next target nodes using conditional `routes` first, falling back to `links`.
    pub fn resolve_next(&self, source_id: NodeId, state: Option<StateKey>) -> Vec<NodeId> {
        if let (Some(key), Some(node)) = (state, self.ir.find_node(source_id)) {
            let routed: Vec<NodeId> = node
                .routes
                .iter()
                .filter(|(k, _)| *k == key)
                .map(|(_, target)| *target)
                .collect();
            if !routed.is_empty() {
                return routed;
            }
        }
        self.links_by_source
            .get(&source_id)
            .cloned()
            .unwrap_or_default()
    }

    /// Runs a bounded BFS traversal starting at `ir.entry_node`.
    pub fn run(&mut self, initial: Packet) -> Result<Vec<FlowEvent>, PipeError> {
        let mut events = Vec::new();
        let mut queue: VecDeque<(Option<NodeId>, NodeId, Packet)> = VecDeque::new();
        queue.push_back((None, self.ir.entry_node, initial));

        let mut steps = 0usize;
        while let Some((prev, curr, input)) = queue.pop_front() {
            if steps >= self.ir.max_steps {
                return Err(PipeError::MaxStepsExceeded(self.ir.max_steps));
            }
            steps += 1;

            let (output, state_key) = match self.pipes.get_mut(&curr) {
                Some(pipe) => pipe.apply(input)?,
                None => (input, None),
            };

            events.push(FlowEvent {
                prev,
                current: curr,
                data: output.clone(),
            });

            for next_id in self.resolve_next(curr, state_key) {
                queue.push_back((Some(curr), next_id, output.clone()));
            }
        }

        Ok(events)
    }
}