//! TelemetryEngine: wraps `raptor_engine::Engine` to measure wall-clock time
//! spent along a pipeline and energy consumed (in kWh).

use raptor_engine::{Engine, FlowEvent, Packet, Pipe, PipeError};
use raptor_ir::{NodeId, PipelineIr};
use std::collections::HashMap;
use std::fs;
use std::time::Instant;

/// Telemetry snapshot emitted after a pipeline execution completes.
#[derive(Debug, Clone)]
pub struct TelemetryReport {
    pub pipeline_id: u64,
    pub elapsed_ns: u128,
    pub energy_uj: u128,
    pub energy_kwh: f64,
    pub source: &'static str, // "rapl" or "tdp_estimate"
    pub events: Vec<FlowEvent>,
}

/// Attempts to read Intel/AMD RAPL energy counter in microjoules (Linux sysfs).
fn read_rapl_uj() -> Option<u64> {
    let raw = fs::read_to_string("/sys/class/powercap/intel-rapl:0/energy_uj").ok()?;
    raw.trim().parse::<u64>().ok()
}

/// Wrapper around `Engine` that measures execution duration and energy in kWh.
pub struct TelemetryEngine {
    pipeline_id: u64,
    engine: Engine,
    rated_watts: u64,
}

impl TelemetryEngine {
    pub fn new(
        pipeline_id: u64,
        ir: PipelineIr,
        pipes: HashMap<NodeId, Box<dyn Pipe>>,
        rated_watts: u64,
    ) -> Self {
        Self {
            pipeline_id,
            engine: Engine::new(ir, pipes),
            rated_watts: rated_watts.max(1),
        }
    }

    pub fn run_measured(&mut self, initial: Packet) -> Result<TelemetryReport, PipeError> {
        let rapl_start = read_rapl_uj();
        let t0 = Instant::now();

        let events = self.engine.run(initial)?;

        let elapsed_ns = t0.elapsed().as_nanos();
        let rapl_end = read_rapl_uj();

        let (energy_uj, source) = match (rapl_start, rapl_end) {
            (Some(s), Some(e)) if e >= s => ((e - s) as u128, "rapl"),
            _ => {
                // Fallback when RAPL is unavailable (e.g. QEMU):
                // energy_uj = watts * seconds * 1_000_000 = watts * elapsed_ns / 1_000
                let est_uj = (self.rated_watts as u128) * elapsed_ns / 1_000;
                (est_uj, "tdp_estimate")
            }
        };

        // 1 kWh = 3.6e9 J = 3.6e12 uJ (Wait: 1 J = 1e6 uJ, 1 kWh = 3_600_000 J = 3.6e12 uJ)
        let energy_kwh = (energy_uj as f64) / 3_600_000_000_000.0;

        Ok(TelemetryReport {
            pipeline_id: self.pipeline_id,
            elapsed_ns,
            energy_uj,
            energy_kwh,
            source,
            events,
        })
    }
}