//! Strictly whole-integer built-in pipes for Raptor OS (NO floating point).
//! Categories:
//!   1000..1099  Whole-Integer Arithmetic
//!   1100..1199  Bitwise & Shift Operators
//!   1200..1299  String Manipulation & Pattern Search
//!   1300..1399  Integer Matrix & Exact Clifford Algebra Cl(p,q,r)
//!   1400..1499  Morphisms (Type-Preserving Structural Conversions)
//!   1500..1599  VM / Runtime (TRexU

pub mod trex;
pub mod catalog;

use raptor_engine::{CliffordMv, IntMatrix, Packet, Pipe, PipeError};
use raptor_ir::StateKey;

// ---------------------------------------------------------------------------
// 1. Whole-Integer Arithmetic (1000..1099)
// ---------------------------------------------------------------------------

pub struct IntAdd(pub i128);
impl Pipe for IntAdd {
    fn apply(&mut self, msg: Packet) -> Result<(Packet, Option<StateKey>), PipeError> {
        match msg {
            Packet::Int(v) => Ok((Packet::Int(v.wrapping_add(self.0)), None)),
            _ => Err(PipeError::Execution("IntAdd expects Packet::Int".into())),
        }
    }
}

pub struct IntMul(pub i128);
impl Pipe for IntMul {
    fn apply(&mut self, msg: Packet) -> Result<(Packet, Option<StateKey>), PipeError> {
        match msg {
            Packet::Int(v) => Ok((Packet::Int(v.wrapping_mul(self.0)), None)),
            _ => Err(PipeError::Execution("IntMul expects Packet::Int".into())),
        }
    }
}

/// Exact Euclidean division emitting quotient; routes state 0 if exact, 1 if remainder != 0.
pub struct IntDivExact(pub i128);
impl Pipe for IntDivExact {
    fn apply(&mut self, msg: Packet) -> Result<(Packet, Option<StateKey>), PipeError> {
        if self.0 == 0 {
            return Err(PipeError::Execution("division by zero".into()));
        }
        match msg {
            Packet::Int(v) => {
                let q = v.div_euclid(self.0);
                let r = v.rem_euclid(self.0);
                let state = if r == 0 { 0 } else { 1 };
                Ok((Packet::Int(q), Some(state)))
            }
            _ => Err(PipeError::Execution("IntDivExact expects Packet::Int".into())),
        }
    }
}

pub struct IntMod(pub i128);
impl Pipe for IntMod {
    fn apply(&mut self, msg: Packet) -> Result<(Packet, Option<StateKey>), PipeError> {
        if self.0 <= 0 {
            return Err(PipeError::Execution("modulus must be positive".into()));
        }
        match msg {
            Packet::Int(v) => Ok((Packet::Int(v.rem_euclid(self.0)), None)),
            _ => Err(PipeError::Execution("IntMod expects Packet::Int".into())),
        }
    }
}

// ---------------------------------------------------------------------------
// 2. Bitwise Operators (1100..1199)
// ---------------------------------------------------------------------------

pub enum BitOp {
    And(u64),
    Or(u64),
    Xor(u64),
    Shl(u32),
    Shr(u32),
    Not,
}

pub struct BitwisePipe(pub BitOp);
impl Pipe for BitwisePipe {
    fn apply(&mut self, msg: Packet) -> Result<(Packet, Option<StateKey>), PipeError> {
        match msg {
            Packet::UInt(v) => {
                let out = match self.0 {
                    BitOp::And(m) => v & m,
                    BitOp::Or(m) => v | m,
                    BitOp::Xor(m) => v ^ m,
                    BitOp::Shl(s) => v.wrapping_shl(s),
                    BitOp::Shr(s) => v.wrapping_shr(s),
                    BitOp::Not => !v,
                };
                Ok((Packet::UInt(out), None))
            }
            _ => Err(PipeError::Execution("BitwisePipe expects Packet::UInt".into())),
        }
    }
}

// ---------------------------------------------------------------------------
// 3. String Manipulation & Pattern Search (1200..1299)
// ---------------------------------------------------------------------------

/// Searches for a literal substring. Routes state 1 on match, 0 on miss,
/// emitting the byte index (or -1 if not found).
pub struct PatternSearch(pub String);
impl Pipe for PatternSearch {
    fn apply(&mut self, msg: Packet) -> Result<(Packet, Option<StateKey>), PipeError> {
        match msg {
            Packet::Text(s) => match s.find(&self.0) {
                Some(idx) => Ok((Packet::Int(idx as i128), Some(1))),
                None => Ok((Packet::Int(-1), Some(0))),
            },
            _ => Err(PipeError::Execution("PatternSearch expects Packet::Text".into())),
        }
    }
}

pub struct StringReplace {
    pub from: String,
    pub to: String,
}
impl Pipe for StringReplace {
    fn apply(&mut self, msg: Packet) -> Result<(Packet, Option<StateKey>), PipeError> {
        match msg {
            Packet::Text(s) => Ok((Packet::Text(s.replace(&self.from, &self.to)), None)),
            _ => Err(PipeError::Execution("StringReplace expects Packet::Text".into())),
        }
    }
}

// ---------------------------------------------------------------------------
// 4. Integer Matrix & Exact Clifford Algebra Cl(p,q,r) (1300..1399)
// ---------------------------------------------------------------------------

/// Right-multiplies an incoming integer matrix by a fixed integer matrix.
pub struct MatrixMul(pub IntMatrix);
impl Pipe for MatrixMul {
    fn apply(&mut self, msg: Packet) -> Result<(Packet, Option<StateKey>), PipeError> {
        match msg {
            Packet::Matrix(a) => {
                if a.cols != self.0.rows {
                    return Err(PipeError::Execution("matrix dimension mismatch".into()));
                }
                let mut data = vec![0i128; a.rows * self.0.cols];
                for i in 0..a.rows {
                    for k in 0..a.cols {
                        let aik = a.data[i * a.cols + k];
                        for j in 0..self.0.cols {
                            data[i * self.0.cols + j] =
                                data[i * self.0.cols + j].wrapping_add(
                                    aik.wrapping_mul(self.0.data[k * self.0.cols + j]),
                                );
                        }
                    }
                }
                Ok((
                    Packet::Matrix(IntMatrix {
                        rows: a.rows,
                        cols: self.0.cols,
                        data,
                    }),
                    None,
                ))
            }
            _ => Err(PipeError::Execution("MatrixMul expects Packet::Matrix".into())),
        }
    }
}

/// Computes the exact geometric product in Cl(p,q,r) over integers (i128):
///   e_i^2 = +1  for i < p
///   e_i^2 = -1  for p <= i < p + q
///   e_i^2 =  0  for p + q <= i < p + q + r
pub struct CliffordGeometricProduct(pub CliffordMv);

impl CliffordGeometricProduct {
    fn basis_mul(a: usize, b: usize, p: u8, q: u8) -> (usize, i128) {
        let mut swaps = 0usize;
        let mut sign = 1i128;
        let mut bit_a = a;
        let mut bit_pos = 0u32;

        while bit_a != 0 {
            if (bit_a & 1) == 1 {
                // Count set bits in `b` strictly below `bit_pos` for anticommutation swaps
                swaps += (b & ((1usize << bit_pos) - 1)).count_ones() as usize;
                // Check metric signature when both blades share this basis vector
                if ((b >> bit_pos) & 1) == 1 {
                    let idx = bit_pos as u8;
                    if idx < p {
                        // e_i^2 = +1
                    } else if idx < p + q {
                        sign = -sign; // e_i^2 = -1
                    } else {
                        return (0, 0); // e_i^2 = 0 (degenerate/PGA null vector)
                    }
                }
            }
            bit_a >>= 1;
            bit_pos += 1;
        }
        if swaps % 2 == 1 {
            sign = -sign;
        }
        (a ^ b, sign)
    }
}

impl Pipe for CliffordGeometricProduct {
    fn apply(&mut self, msg: Packet) -> Result<(Packet, Option<StateKey>), PipeError> {
        match msg {
            Packet::Multivector(lhs) => {
                if lhs.p != self.0.p || lhs.q != self.0.q || lhs.r != self.0.r {
                    return Err(PipeError::Execution("Clifford signature mismatch".into()));
                }
                let dim = lhs.coeffs.len();
                let mut out = vec![0i128; dim];
                for a in 0..dim {
                    if lhs.coeffs[a] == 0 {
                        continue;
                    }
                    for b in 0..dim {
                        if self.0.coeffs[b] == 0 {
                            continue;
                        }
                        let (blade, sign) = Self::basis_mul(a, b, lhs.p, lhs.q);
                        if sign != 0 {
                            out[blade] = out[blade].wrapping_add(
                                sign * lhs.coeffs[a].wrapping_mul(self.0.coeffs[b]),
                            );
                        }
                    }
                }
                Ok((
                    Packet::Multivector(CliffordMv {
                        p: lhs.p,
                        q: lhs.q,
                        r: lhs.r,
                        coeffs: out,
                    }),
                    None,
                ))
            }
            _ => Err(PipeError::Execution(
                "CliffordGeometricProduct expects Packet::Multivector".into(),
            )),
        }
    }
}

// ---------------------------------------------------------------------------
// 5. Morphisms (1400..1499): Matrix <-> String, Multivector -> Matrix
// ---------------------------------------------------------------------------

/// Morphism: `IntMatrix` -> `String` (compact semicolon-separated rows, comma-separated cols).
pub struct MatrixToString;
impl Pipe for MatrixToString {
    fn apply(&mut self, msg: Packet) -> Result<(Packet, Option<StateKey>), PipeError> {
        match msg {
            Packet::Matrix(m) => {
                let rows: Vec<String> = (0..m.rows)
                    .map(|r| {
                        let start = r * m.cols;
                        m.data[start..start + m.cols]
                            .iter()
                            .map(|v| v.to_string())
                            .collect::<Vec<_>>()
                            .join(",")
                    })
                    .collect();
                Ok((Packet::Text(rows.join(";")), None))
            }
            _ => Err(PipeError::Execution("MatrixToString expects Packet::Matrix".into())),
        }
    }
}

/// Morphism: `String` ("1,2;3,4") -> `IntMatrix`.
pub struct StringToMatrix;
impl Pipe for StringToMatrix {
    fn apply(&mut self, msg: Packet) -> Result<(Packet, Option<StateKey>), PipeError> {
        match msg {
            Packet::Text(s) => {
                let mut rows_vec: Vec<Vec<i128>> = Vec::new();
                for line in s.split(';').filter(|l| !l.trim().is_empty()) {
                    let row: Result<Vec<i128>, _> =
                        line.split(',').map(|c| c.trim().parse::<i128>()).collect();
                    rows_vec.push(row.map_err(|e| PipeError::Execution(e.to_string()))?);
                }
                let rows = rows_vec.len();
                let cols = rows_vec.first().map_or(0, |r| r.len());
                if rows_vec.iter().any(|r| r.len() != cols) {
                    return Err(PipeError::Execution("ragged matrix string".into()));
                }
                let data = rows_vec.into_iter().flatten().collect();
                Ok((Packet::Matrix(IntMatrix { rows, cols, data }), None))
            }
            _ => Err(PipeError::Execution("StringToMatrix expects Packet::Text".into())),
        }
    }
}

/// Morphism: `CliffordMv` -> `IntMatrix` (left-regular matrix representation).
pub struct MultivectorToMatrix;
impl Pipe for MultivectorToMatrix {
    fn apply(&mut self, msg: Packet) -> Result<(Packet, Option<StateKey>), PipeError> {
        match msg {
            Packet::Multivector(mv) => {
                let n = mv.coeffs.len();
                let mut data = vec![0i128; n * n];
                let prod = CliffordGeometricProduct(mv);
                for col in 0..n {
                    let mut basis = vec![0i128; n];
                    basis[col] = 1;
                    let mut mv_basis = prod.0.clone();
                    mv_basis.coeffs = basis;
                    if let Ok((Packet::Multivector(res), _)) =
                        CliffordGeometricProduct(mv_basis).apply(Packet::Multivector(prod.0.clone()))
                    {
                        for row in 0..n {
                            data[row * n + col] = res.coeffs[row];
                        }
                    }
                }
                Ok((Packet::Matrix(IntMatrix { rows: n, cols: n, data }), None))
            }
            _ => Err(PipeError::Execution(
                "MultivectorToMatrix expects Packet::Multivector".into(),
            )),
        }
    }
}