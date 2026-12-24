//! Strictly numeric Intermediate Representation (IR) for Raptor OS.
//! Zero JSON parsing occurs here or in the hot execution loop.

/// Numeric interface type IDs.
pub type InterfaceId = u32;
pub const IFACE_NUMBER: InterfaceId = 0;
pub const IFACE_STRING: InterfaceId = 1;
pub const IFACE_VECTOR: InterfaceId = 2;

/// Unique node identifier within a pipeline graph.
pub type NodeId = u32;

/// Built-in pipe type identifier (e.g., 0: Identity, 1000: Adder, 9999: FIFO).
pub type PipeTypeId = u32;

/// Numeric state key used for conditional routing (`route: { [stateKey]: targetId }`).
pub type StateKey = u32;

/// Domain (+) and Image (x) interface contract for a pipe node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contract {
    /// Accepted input interface IDs (`domain (+)`).
    pub domain: Vec<InterfaceId>,
    /// Emitted output interface IDs (`image (x)`).
    pub image: Vec<InterfaceId>,
}

impl Contract {
    pub fn new(domain: Vec<InterfaceId>, image: Vec<InterfaceId>) -> Self {
        Self { domain, image }
    }
}

/// A single node in the invariant pipeline topology.
#[derive(Debug, Clone)]
pub struct Node {
    pub id: NodeId,
    pub pipe_type: PipeTypeId,
    pub contract: Contract,
    /// Optional conditional routing table: `(state_key, target_node_id)`.
    /// Kept as a compact Vec for zero-hash, cache-friendly scanning on small fan-outs.
    pub routes: Vec<(StateKey, NodeId)>,
}

/// A directed edge connecting two nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Link {
    pub source: NodeId,
    pub target: NodeId,
}

/// Complete, invariant graph topology executed identically across all Raptor Series engines.
#[derive(Debug, Clone)]
pub struct PipelineIr {
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    pub entry_node: NodeId,
    pub max_steps: usize,
}

impl PipelineIr {
    pub fn find_node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
}