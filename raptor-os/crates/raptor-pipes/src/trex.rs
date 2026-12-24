//! TRexU (Trailer Executing Unit) pipe for Raptor OS.
//! Strictly whole-integer, zero-JSON hot execution of `H|LIST|CONTROL|RESULT` Trailers.
//!
//! Category: 1500..=1599 (VM / Runtime)
//! Input:    Packet::Text("H|LIST|CONTROL|RESULT")
//! Output:   Final `Packet` result, with optional StateKey (0 = halted cleanly).

use raptor_engine::{IntMatrix, Packet, Pipe, PipeError};
use raptor_ir::StateKey;

/// Lightweight execution context passed alongside a Trailer (zero JSON, zero float).
#[derive(Debug, Clone, Default)]
pub struct TRexContext {
    pub arg_int: Option<i128>,
    pub arg_str: Option<String>,
    pub arg_str2: Option<String>,
    pub arg_bool: Option<bool>,
    pub arg_matrix: Option<IntMatrix>,
    pub shape: Option<(usize, usize)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlSpec {
    Always,
    Never,
    Count(usize),
    Lt(i128),
    Gt(i128),
    Contains(String),
}

#[derive(Debug, Clone)]
pub struct TrailerState {
    pub header: usize,
    pub list: Vec<u32>,
    pub result: Packet,
    pub control: Vec<ControlSpec>,
    pub metrics: Vec<u64>,
    pub execution_counts: Vec<usize>,
    pub halted: bool,
}

impl TrailerState {
    pub fn new(
        header: usize,
        list: Vec<u32>,
        result: Packet,
        control: Vec<ControlSpec>,
    ) -> Result<Self, PipeError> {
        let n = list.len();
        if !control.is_empty() && control.len() != n {
            return Err(PipeError::Execution(
                "DATA.control length must match LIST length".into(),
            ));
        }
        let aligned_control = if control.is_empty() {
            vec![ControlSpec::Always; n]
        } else {
            control
        };
        Ok(Self {
            header,
            list,
            result,
            control: aligned_control,
            metrics: vec![0; n],
            execution_counts: vec![0; n],
            halted: false,
        })
    }

    /// Parses compact `H|LIST|CONTROL|RESULT` without JSON.
    /// Example: `0|1.3.1|<count:2,count:1,count:1>|0`
    pub fn parse_compact(raw: &str) -> Result<Self, PipeError> {
        let parts: Vec<&str> = raw.split('|').map(str::trim).collect();
        if parts.len() != 4 {
            return Err(PipeError::Execution(
                "compact Trailer expects 4 sections: H|LIST|CONTROL|RESULT".into(),
            ));
        }

        let header: usize = parts[0]
            .parse()
            .map_err(|_| PipeError::Execution("invalid Trailer header H".into()))?;

        let list: Vec<u32> = if parts[1].is_empty() {
            Vec::new()
        } else {
            parts[1]
                .split('.')
                .map(|s| {
                    s.trim()
                        .parse::<u32>()
                        .map_err(|_| PipeError::Execution(format!("invalid LIST op '{s}'")))
                })
                .collect::<Result<Vec<_>, _>>()?
        };

        let control = parse_control_vector(parts[2])?;
        let result = parse_scalar_packet(parts[3]);

        Self::new(header, list, result, control)
    }
}

fn parse_scalar_packet(raw: &str) -> Packet {
    match raw {
        "true" => Packet::Bool(true),
        "false" => Packet::Bool(false),
        "" => Packet::Empty,
        s => match s.parse::<i128>() {
            Ok(n) => Packet::Int(n),
            Err(_) => Packet::Text(s.to_string()),
        },
    }
}

fn parse_control_vector(raw: &str) -> Result<Vec<ControlSpec>, PipeError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    if !trimmed.starts_with('<') || !trimmed.ends_with('>') {
        return Err(PipeError::Execution(
            "control vector must be enclosed in <...>".into(),
        ));
    }
    let body = trimmed[1..trimmed.len() - 1].trim();
    if body.is_empty() {
        return Ok(Vec::new());
    }

    body.split(',')
        .map(|entry| {
            let entry = entry.trim();
            let (id, param) = match entry.find(':') {
                Some(idx) => (entry[..idx].trim(), entry[idx + 1..].trim()),
                None => (entry, ""),
            };
            // Strip optional `key=` prefix (e.g. `x=10`, `n=3`, `s=abc`)
            let val = match param.find('=') {
                Some(idx) => param[idx + 1..].trim(),
                None => param,
            };
            match id {
                "always" => Ok(ControlSpec::Always),
                "never" => Ok(ControlSpec::Never),
                "count" => val
                    .parse::<usize>()
                    .map(ControlSpec::Count)
                    .map_err(|_| PipeError::Execution(format!("invalid count '{val}'"))),
                "lt" => val
                    .parse::<i128>()
                    .map(ControlSpec::Lt)
                    .map_err(|_| PipeError::Execution(format!("invalid lt '{val}'"))),
                "gt" => val
                    .parse::<i128>()
                    .map(ControlSpec::Gt)
                    .map_err(|_| PipeError::Execution(format!("invalid gt '{val}'"))),
                "contains" => Ok(ControlSpec::Contains(val.to_string())),
                other => Err(PipeError::Execution(format!(
                    "unknown control predicate '{other}'"
                ))),
            }
        })
        .collect()
}

/// Evaluates whether the control predicate at `position` allows execution.
fn evaluate_control(state: &TrailerState, position: usize) -> bool {
    match &state.control[position] {
        ControlSpec::Always => true,
        ControlSpec::Never => false,
        ControlSpec::Count(target) => state.execution_counts[position] < *target,
        ControlSpec::Lt(threshold) => matches!(state.result, Packet::Int(v) if v < *threshold),
        ControlSpec::Gt(threshold) => matches!(state.result, Packet::Int(v) if v > *threshold),
        ControlSpec::Contains(needle) => {
            matches!(&state.result, Packet::Text(s) if s.contains(needle.as_str()))
        }
    }
}

/// Complete integer-only operator dispatcher covering all catalog.rs families.
///
/// Families covered:
///   0              Core (nop)
///   1..=4,10..=19  Arithmetic (whole-integer; floor/ceil/round are identity on i128)
///   20..=23        Boolean
///   24..=31        Comparison
///   40..=45        Bitwise
///   5..=7,50..=59  String
///   8..=9,80..=85  Array (over semicolon-delimited Text)
///   150..=190      Morphisms (cross-domain bridges)
///   200..=209      Matrix (exact integer linear algebra)
fn exec_operator(
    op_index: u32,
    input: Packet,
    ctx: &TRexContext,
) -> Result<Packet, PipeError> {
    match (op_index, input) {
        // -------------------------------------------------------------------
        // Core (0)
        // -------------------------------------------------------------------
        (0, pkt) => Ok(pkt),

        // -------------------------------------------------------------------
        // Arithmetic (1..=4, 10..=19) — strictly whole-integer
        // -------------------------------------------------------------------
        (1, Packet::Int(v)) => Ok(Packet::Int(v.wrapping_add(1))),
        (2, Packet::Int(v)) => Ok(Packet::Int(v.wrapping_sub(1))),
        (3, Packet::Int(v)) => Ok(Packet::Int(v.wrapping_mul(2))),
        (4, Packet::Int(v)) => Ok(Packet::Int(v.div_euclid(2))),
        (10, Packet::Int(v)) => Ok(Packet::Int(v.wrapping_add(ctx.arg_int.unwrap_or(0)))),
        (11, Packet::Int(v)) => Ok(Packet::Int(v.wrapping_sub(ctx.arg_int.unwrap_or(0)))),
        (12, Packet::Int(v)) => Ok(Packet::Int(v.wrapping_mul(ctx.arg_int.unwrap_or(1)))),
        (13, Packet::Int(v)) => {
            let d = ctx.arg_int.unwrap_or(1);
            if d == 0 {
                return Err(PipeError::Execution("TRexU division by zero".into()));
            }
            Ok(Packet::Int(v.div_euclid(d)))
        }
        (14, Packet::Int(v)) => {
            let d = ctx.arg_int.unwrap_or(1);
            if d == 0 {
                return Err(PipeError::Execution("TRexU modulo by zero".into()));
            }
            Ok(Packet::Int(v.rem_euclid(d)))
        }
        (15, Packet::Int(v)) => Ok(Packet::Int(v.wrapping_neg())),
        (16, Packet::Int(v)) => Ok(Packet::Int(v.wrapping_abs())),
        // floor / ceil / round are identity morphisms on whole integers
        (17..=19, Packet::Int(v)) => Ok(Packet::Int(v)),

        // -------------------------------------------------------------------
        // Boolean (20..=23)
        // -------------------------------------------------------------------
        (20, Packet::Bool(b)) => Ok(Packet::Bool(!b)),
        (21, Packet::Bool(b)) => Ok(Packet::Bool(b && ctx.arg_bool.unwrap_or(false))),
        (22, Packet::Bool(b)) => Ok(Packet::Bool(b || ctx.arg_bool.unwrap_or(false))),
        (23, Packet::Bool(b)) => Ok(Packet::Bool(b ^ ctx.arg_bool.unwrap_or(false))),

        // -------------------------------------------------------------------
        // Comparison (24..=31)
        // -------------------------------------------------------------------
        (24, Packet::Int(v)) => Ok(Packet::Bool(v == ctx.arg_int.unwrap_or(0))),
        (25, Packet::Int(v)) => Ok(Packet::Bool(v != ctx.arg_int.unwrap_or(0))),
        (26, Packet::Int(v)) => Ok(Packet::Bool(v < ctx.arg_int.unwrap_or(0))),
        (27, Packet::Int(v)) => Ok(Packet::Bool(v <= ctx.arg_int.unwrap_or(0))),
        (28, Packet::Int(v)) => Ok(Packet::Bool(v > ctx.arg_int.unwrap_or(0))),
        (29, Packet::Int(v)) => Ok(Packet::Bool(v >= ctx.arg_int.unwrap_or(0))),
        (30, pkt) => Ok(Packet::Bool(matches!(pkt, Packet::Empty))),
        (31, pkt) => Ok(Packet::Bool(!matches!(pkt, Packet::Empty))),

        // -------------------------------------------------------------------
        // Bitwise (40..=45)
        // -------------------------------------------------------------------
        (40, Packet::UInt(v)) => Ok(Packet::UInt(v & (ctx.arg_int.unwrap_or(0) as u64))),
        (41, Packet::UInt(v)) => Ok(Packet::UInt(v | (ctx.arg_int.unwrap_or(0) as u64))),
        (42, Packet::UInt(v)) => Ok(Packet::UInt(v ^ (ctx.arg_int.unwrap_or(0) as u64))),
        (43, Packet::UInt(v)) => Ok(Packet::UInt(!v)),
        (44, Packet::UInt(v)) => Ok(Packet::UInt(v.wrapping_shl(ctx.arg_int.unwrap_or(0) as u32))),
        (45, Packet::UInt(v)) => Ok(Packet::UInt(v.wrapping_shr(ctx.arg_int.unwrap_or(0) as u32))),

        // -------------------------------------------------------------------
        // String (5..=7, 50..=59)
        // -------------------------------------------------------------------
        (5, Packet::Text(s)) => Ok(Packet::Text(s.chars().rev().collect())),
        (6, Packet::Text(s)) => Ok(Packet::Text(s.to_uppercase())),
        (7, Packet::Text(s)) => Ok(Packet::Text(s.to_lowercase())),
        (50, Packet::Text(s)) => Ok(Packet::Text(format!(
            "{s}{}",
            ctx.arg_str.as_deref().unwrap_or("")
        ))),
        (51, Packet::Text(s)) => Ok(Packet::Text(s.trim().to_string())),
        (52, Packet::Text(s)) => Ok(Packet::Int(s.len() as i128)),
        (53, Packet::Text(s)) => Ok(Packet::Bool(
            s.contains(ctx.arg_str.as_deref().unwrap_or("")),
        )),
        (54, Packet::Text(s)) => Ok(Packet::Bool(
            s.starts_with(ctx.arg_str.as_deref().unwrap_or("")),
        )),
        (55, Packet::Text(s)) => Ok(Packet::Bool(
            s.ends_with(ctx.arg_str.as_deref().unwrap_or("")),
        )),
        (56, Packet::Text(s)) => {
            let from = ctx.arg_str.as_deref().unwrap_or("");
            let to = ctx.arg_str2.as_deref().unwrap_or("");
            Ok(Packet::Text(s.replace(from, to)))
        }
        (57, Packet::Text(s)) => {
            let start = ctx.arg_int.unwrap_or(0).max(0) as usize;
            let chars: Vec<char> = s.chars().collect();
            let start = start.min(chars.len());
            Ok(Packet::Text(chars[start..].iter().collect()))
        }
        (58, Packet::Text(s)) => {
            let target = ctx.arg_int.unwrap_or(0).max(0) as usize;
            Ok(Packet::Text(format!("{s:>width$}", width = target)))
        }
        (59, Packet::Text(s)) => {
            let target = ctx.arg_int.unwrap_or(0).max(0) as usize;
            Ok(Packet::Text(format!("{s:<width$}", width = target)))
        }

        // -------------------------------------------------------------------
        // Array (8..=9, 80..=85) — represented compactly as `Text` items joined by `;`
        // -------------------------------------------------------------------
        (8, Packet::Text(s)) => Ok(Packet::Text(
            s.split_whitespace().collect::<Vec<_>>().join(";"),
        )),
        (9, Packet::Text(s)) => Ok(Packet::Text(s.split(';').collect::<Vec<_>>().join(""))),
        (80, Packet::Text(s)) => {
            let sep = ctx.arg_str.as_deref().unwrap_or(" ");
            Ok(Packet::Text(s.split(sep).collect::<Vec<_>>().join(";")))
        }
        (81, Packet::Text(s)) => {
            let sep = ctx.arg_str.as_deref().unwrap_or("");
            Ok(Packet::Text(s.split(';').collect::<Vec<_>>().join(sep)))
        }
        (82, Packet::Text(s)) => {
            let len = if s.is_empty() { 0 } else { s.split(';').count() };
            Ok(Packet::Int(len as i128))
        }
        (83, Packet::Text(s)) => {
            let idx = ctx.arg_int.unwrap_or(0).max(0) as usize;
            let item = s.split(';').nth(idx).unwrap_or("");
            Ok(Packet::Text(item.to_string()))
        }
        (84, Packet::Text(s)) => {
            let item = ctx.arg_str.as_deref().unwrap_or("");
            if s.is_empty() {
                Ok(Packet::Text(item.to_string()))
            } else {
                Ok(Packet::Text(format!("{s};{item}")))
            }
        }
        (85, Packet::Text(s)) => Ok(Packet::Text(s.replace(',', ";"))),

        // -------------------------------------------------------------------
        // Morphisms (150..=190) — Cross-Domain Type Bridges
        // -------------------------------------------------------------------
        (150, Packet::Int(v)) => Ok(Packet::Text(v.to_string())),
        (156, Packet::Int(v)) => Ok(Packet::Matrix(IntMatrix {
            rows: 1,
            cols: 1,
            data: vec![v],
        })),
        (160, Packet::Text(s)) => s
            .trim()
            .parse::<i128>()
            .map(Packet::Int)
            .map_err(|e| PipeError::Execution(e.to_string())),
        (170, Packet::Text(s)) => {
            let sep = ctx.arg_str.as_deref().unwrap_or("");
            Ok(Packet::Text(s.split(';').collect::<Vec<_>>().join(sep)))
        }
        (174, Packet::Text(s)) => {
            let vals: Result<Vec<i128>, _> = s
                .split(|c| c == ',' || c == ';')
                .filter(|x| !x.trim().is_empty())
                .map(|x| x.trim().parse::<i128>())
                .collect();
            let data = vals.map_err(|e| PipeError::Execution(e.to_string()))?;
            let (rows, cols) = ctx.shape.unwrap_or((1, data.len()));
            if rows * cols != data.len() {
                return Err(PipeError::Execution("array_to_matrix dimension mismatch".into()));
            }
            Ok(Packet::Matrix(IntMatrix { rows, cols, data }))
        }
        (175, Packet::Matrix(m)) => Ok(Packet::Text(
            m.data
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(";"),
        )),
        (180, Packet::Bool(b)) => Ok(Packet::Int(if b { 1 } else { 0 })),
        // 190: morph_trailer — handled as an identity passthrough at the single-op level
        (190, pkt) => Ok(pkt),

        // -------------------------------------------------------------------
        // Matrix (200..=209) — Exact Integer Linear Algebra
        // -------------------------------------------------------------------
        (200, Packet::Matrix(a)) => {
            let b = ctx
                .arg_matrix
                .as_ref()
                .ok_or_else(|| PipeError::Execution("matrix_add requires ctx.arg_matrix".into()))?;
            if a.rows != b.rows || a.cols != b.cols {
                return Err(PipeError::Execution("matrix_add dimension mismatch".into()));
            }
            let data = a
                .data
                .iter()
                .zip(b.data.iter())
                .map(|(x, y)| x.wrapping_add(*y))
                .collect();
            Ok(Packet::Matrix(IntMatrix {
                rows: a.rows,
                cols: a.cols,
                data,
            }))
        }
        (201, Packet::Matrix(a)) => {
            let b = ctx
                .arg_matrix
                .as_ref()
                .ok_or_else(|| PipeError::Execution("matrix_sub requires ctx.arg_matrix".into()))?;
            if a.rows != b.rows || a.cols != b.cols {
                return Err(PipeError::Execution("matrix_sub dimension mismatch".into()));
            }
            let data = a
                .data
                .iter()
                .zip(b.data.iter())
                .map(|(x, y)| x.wrapping_sub(*y))
                .collect();
            Ok(Packet::Matrix(IntMatrix {
                rows: a.rows,
                cols: a.cols,
                data,
            }))
        }
        (202, Packet::Matrix(a)) => {
            let b = ctx
                .arg_matrix
                .as_ref()
                .ok_or_else(|| PipeError::Execution("matrix_dot requires ctx.arg_matrix".into()))?;
            if a.cols != b.rows {
                return Err(PipeError::Execution("matrix_dot dimension mismatch".into()));
            }
            let mut data = vec![0i128; a.rows * b.cols];
            for i in 0..a.rows {
                for k in 0..a.cols {
                    let aik = a.data[i * a.cols + k];
                    for j in 0..b.cols {
                        data[i * b.cols + j] =
                            data[i * b.cols + j].wrapping_add(aik.wrapping_mul(b.data[k * b.cols + j]));
                    }
                }
            }
            Ok(Packet::Matrix(IntMatrix {
                rows: a.rows,
                cols: b.cols,
                data,
            }))
        }
        (203, Packet::Matrix(a)) => {
            let mut data = vec![0i128; a.rows * a.cols];
            for r in 0..a.rows {
                for c in 0..a.cols {
                    data[c * a.rows + r] = a.data[r * a.cols + c];
                }
            }
            Ok(Packet::Matrix(IntMatrix {
                rows: a.cols,
                cols: a.rows,
                data,
            }))
        }
        (204, Packet::Matrix(a)) => {
            let s = ctx.arg_int.unwrap_or(1);
            let data = a.data.iter().map(|v| v.wrapping_mul(s)).collect();
            Ok(Packet::Matrix(IntMatrix {
                rows: a.rows,
                cols: a.cols,
                data,
            }))
        }
        (208, Packet::Matrix(a)) => Ok(Packet::Text(
            a.data
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(";"),
        )),
        (209, Packet::Text(s)) => exec_operator(174, Packet::Text(s), ctx),

        // Note: 110 (json_stringify), 111 (json_parse), and 112..=115 (object_*)
        // belong exclusively to the edge `raptor-codec` boundary — never inside TRexU.
        (op, _) => Err(PipeError::Execution(format!(
            "unsupported TRexU operator {op} for packet type"
        ))),
    }
}

/// Pipe wrapper around the TRexU virtual machine.
pub struct TRexUPipe {
    pub max_steps: usize,
    pub context: TRexContext,
}

impl Default for TRexUPipe {
    fn default() -> Self {
        Self {
            max_steps: 10_000,
            context: TRexContext::default(),
        }
    }
}

impl TRexUPipe {
    pub fn run_state(&self, mut state: TrailerState) -> Result<TrailerState, PipeError> {
        let mut steps = 0usize;

        while !state.halted {
            if steps >= self.max_steps {
                return Err(PipeError::MaxStepsExceeded(self.max_steps));
            }
            if state.header >= state.list.len() {
                state.halted = true;
                break;
            }

            let pos = state.header;
            if !evaluate_control(&state, pos) {
                state.header += 1;
                if state.header >= state.list.len() {
                    state.halted = true;
                }
            } else {
                let op_index = state.list[pos];
                let next_res = exec_operator(op_index, state.result, &self.context)?;
                state.result = next_res;
                state.execution_counts[pos] += 1;
                state.metrics[pos] += 1;
            }
            steps += 1;
        }

        Ok(state)
    }
}

impl Pipe for TRexUPipe {
    fn apply(&mut self, msg: Packet) -> Result<(Packet, Option<StateKey>), PipeError> {
        match msg {
            Packet::Text(raw) => {
                let initial = TrailerState::parse_compact(&raw)?;
                let final_state = self.run_state(initial)?;
                Ok((final_state.result, Some(0)))
            }
            _ => Err(PipeError::Execution(
                "TRexUPipe expects Packet::Text in compact H|LIST|CONTROL|RESULT format".into(),
            )),
        }
    }
}