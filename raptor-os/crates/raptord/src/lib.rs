//! raptord: Event-driven runtime daemon for Raptor OS.
//! - Maintains a buffer of statically verified, compiled pipelines.
//! - Dispatches incoming OS events onto a small, fixed pool of worker threads
//!   using a strict priority queue (Critical > High > Normal > Low).
//! - Zero standing per-pipeline threads, zero JSON, zero floating point.

pub mod net;
pub mod telemetry;

pub mod config;
pub mod sp;
pub mod system;

use raptor_engine::{Engine, FlowEvent, Packet, Pipe, PipeError};
use raptor_ir::{NodeId, PipelineIr};
use raptor_verify::{verify_pipeline, VerifyError};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use thiserror::Error;

pub type PipelineId = u64;

/// Scheduling priority for incoming OS events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Low = 0,
    Normal = 1,
    High = 2,
    Critical = 3,
}

#[derive(Debug, Error)]
pub enum DaemonError {
    #[error("pipeline verification failed: {0}")]
    Verify(#[from] VerifyError),
    #[error("unknown pipeline id {0}")]
    NotFound(PipelineId),
    #[error("pipe execution error: {0}")]
    Exec(#[from] PipeError),
    #[error("scheduler queue closed")]
    QueueClosed,
}

/// Factory function that instantiates fresh stateful pipes for a pipeline run.
pub type PipeFactory = Arc<dyn Fn() -> HashMap<NodeId, Box<dyn Pipe>> + Send + Sync>;

/// Compiled, statically verified pipeline stored in the ready buffer.
pub struct CompiledPipeline {
    pub id: PipelineId,
    pub ir: PipelineIr,
    pub factory: PipeFactory,
}

/// Buffer of ready-to-execute compiled pipelines.
#[derive(Default)]
pub struct PipelineBuffer {
    pipelines: HashMap<PipelineId, Arc<CompiledPipeline>>,
}

impl PipelineBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Statically verifies the IR before admitting it into the ready buffer.
    pub fn register(
        &mut self,
        id: PipelineId,
        ir: PipelineIr,
        factory: PipeFactory,
    ) -> Result<Arc<CompiledPipeline>, DaemonError> {
        verify_pipeline(&ir)?;
        let compiled = Arc::new(CompiledPipeline { id, ir, factory });
        self.pipelines.insert(id, Arc::clone(&compiled));
        Ok(compiled)
    }

    pub fn remove(&mut self, id: PipelineId) -> Option<Arc<CompiledPipeline>> {
        self.pipelines.remove(&id)
    }

    pub fn get(&self, id: PipelineId) -> Option<Arc<CompiledPipeline>> {
        self.pipelines.get(&id).cloned()
    }

    pub fn list_ids(&self) -> Vec<PipelineId> {
        self.pipelines.keys().copied().collect()
    }
}

/// An incoming OS event scheduled for execution.
struct ScheduledTask {
    priority: Priority,
    seq: u64,
    pipeline: Arc<CompiledPipeline>,
    input: Packet,
    on_complete: Option<Box<dyn FnOnce(Result<Vec<FlowEvent>, PipeError>) + Send>>,
}

impl PartialEq for ScheduledTask {
    fn eq(&self, other: &Self) -> bool {
        self.priority == other.priority && self.seq == other.seq
    }
}

impl Eq for ScheduledTask {}

impl PartialOrd for ScheduledTask {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Higher priority runs first; ties break FIFO by lower sequence number.
impl Ord for ScheduledTask {
    fn cmp(&self, other: &Self) -> Ordering {
        self.priority
            .cmp(&other.priority)
            .then_with(|| other.seq.cmp(&self.seq))
    }
}

struct SharedQueue {
    heap: BinaryHeap<ScheduledTask>,
    next_seq: u64,
    closed: bool,
}

/// Fixed-size pool of pre-warmed worker threads running `Engine` instances on demand.
pub struct EnginePool {
    shared: Arc<(Mutex<SharedQueue>, Condvar)>,
    workers: Vec<JoinHandle<()>>,
}

impl EnginePool {
    pub fn new(worker_count: usize) -> Self {
        let workers_n = worker_count.max(1);
        let shared = Arc::new((
            Mutex::new(SharedQueue {
                heap: BinaryHeap::new(),
                next_seq: 0,
                closed: false,
            }),
            Condvar::new(),
        ));

        let mut workers = Vec::with_capacity(workers_n);
        for worker_id in 0..workers_n {
            let shared_ref = Arc::clone(&shared);
            let handle = thread::Builder::new()
                .name(format!("raptor-engine-{worker_id}"))
                .spawn(move || worker_loop(shared_ref))
                .expect("failed to spawn raptor engine worker");
            workers.push(handle);
        }

        Self { shared, workers }
    }

    /// Submits an event to the priority queue and returns immediately.
    pub fn dispatch(
        &self,
        pipeline: Arc<CompiledPipeline>,
        input: Packet,
        priority: Priority,
        on_complete: Option<Box<dyn FnOnce(Result<Vec<FlowEvent>, PipeError>) + Send>>,
    ) -> Result<(), DaemonError> {
        let (lock, cvar) = &*self.shared;
        let mut q = lock.lock().unwrap();
        if q.closed {
            return Err(DaemonError::QueueClosed);
        }
        let seq = q.next_seq;
        q.next_seq = q.next_seq.wrapping_add(1);
        q.heap.push(ScheduledTask {
            priority,
            seq,
            pipeline,
            input,
            on_complete,
        });
        cvar.notify_one();
        Ok(())
    }

    pub fn shutdown(mut self) {
        let (lock, cvar) = &*self.shared;
        {
            let mut q = lock.lock().unwrap();
            q.closed = true;
            cvar.notify_all();
        }
        for handle in self.workers.drain(..) {
            let _ = handle.join();
        }
    }
}

fn worker_loop(shared: Arc<(Mutex<SharedQueue>, Condvar)>) {
    let (lock, cvar) = &*shared;
    loop {
        let task = {
            let mut q = lock.lock().unwrap();
            while q.heap.is_empty() && !q.closed {
                q = cvar.wait(q).unwrap();
            }
            if q.closed && q.heap.is_empty() {
                return;
            }
            q.heap.pop()
        };

        if let Some(task) = task {
            let pipes = (task.pipeline.factory)();
            let mut engine = Engine::new(task.pipeline.ir.clone(), pipes);
            let result = engine.run(task.input);
            if let Some(cb) = task.on_complete {
                cb(result);
            }
        }
    }
}

/// Top-level daemon combining the compiled pipeline buffer and bounded engine pool.
pub struct RaptorDaemon {
    pub buffer: PipelineBuffer,
    pub pool: EnginePool,
}

impl RaptorDaemon {
    pub fn new(worker_count: usize) -> Self {
        Self {
            buffer: PipelineBuffer::new(),
            pool: EnginePool::new(worker_count),
        }
    }

    pub fn dispatch_event(
        &self,
        pipeline_id: PipelineId,
        input: Packet,
        priority: Priority,
        on_complete: Option<Box<dyn FnOnce(Result<Vec<FlowEvent>, PipeError>) + Send>>,
    ) -> Result<(), DaemonError> {
        let compiled = self
            .buffer
            .get(pipeline_id)
            .ok_or(DaemonError::NotFound(pipeline_id))?;
        self.pool.dispatch(compiled, input, priority, on_complete)
    }

    pub fn shutdown(self) {
        self.pool.shutdown();
    }
}