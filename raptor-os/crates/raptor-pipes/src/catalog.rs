//! Static compile-time translation of `catalog.json` (TDPnet TRex Operator Catalog v0.1.0).
//! Zero runtime JSON parsing, zero heap allocation for lookups.

pub const CATALOG_VERSION: &str = "0.1.0";
pub const CATALOG_NAME: &str = "TDPnet TRex Operator Catalog";
pub const RUNTIME_NAME: &str = "TRex";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Determinism {
    Deterministic,
    DeterministicIfValidJson,
    HostDefined,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inspectability {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, Copy)]
pub struct ParamSpec {
    pub name: &'static str,
    pub param_type: &'static str,
    pub required: bool,
    pub description: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct ControlPredicateSpec {
    pub id: &'static str,
    pub summary: &'static str,
    pub params: &'static [ParamSpec],
    pub determinism: Determinism,
    pub inspectability: Inspectability,
}

#[derive(Debug, Clone, Copy)]
pub struct FamilySpec {
    pub id: &'static str,
    pub index_ranges: &'static [&'static str],
    pub summary: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct ContextArgSpec {
    pub name: &'static str,
    pub arg_type: &'static str,
    pub required: bool,
    pub description: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct OperatorSpec {
    pub index: u32,
    pub name: &'static str,
    pub family: &'static str,
    pub summary: &'static str,
    pub description: &'static str,
    pub input_kind: &'static str,
    pub output_kind: &'static str,
    pub context_args: &'static [ContextArgSpec],
    pub determinism: Determinism,
    pub side_effects: bool,
}

// ---------------------------------------------------------------------------
// Control Predicates
// ---------------------------------------------------------------------------

pub const CONTROL_PREDICATES: &[ControlPredicateSpec] = &[
    ControlPredicateSpec {
        id: "always",
        summary: "Always allows execution at the current LIST position",
        params: &[],
        determinism: Determinism::Deterministic,
        inspectability: Inspectability::High,
    },
    ControlPredicateSpec {
        id: "never",
        summary: "Never allows execution; the executor advances H",
        params: &[],
        determinism: Determinism::Deterministic,
        inspectability: Inspectability::High,
    },
    ControlPredicateSpec {
        id: "count",
        summary: "Allows execution exactly n times at the current LIST position",
        params: &[ParamSpec {
            name: "n",
            param_type: "integer",
            required: false,
            description: "Maximum executions at this LIST position. Positional form also allowed.",
        }],
        determinism: Determinism::Deterministic,
        inspectability: Inspectability::High,
    },
    ControlPredicateSpec {
        id: "lt",
        summary: "Allows execution while numeric result is less than x",
        params: &[ParamSpec {
            name: "x",
            param_type: "number",
            required: false,
            description: "Threshold. Positional form also allowed.",
        }],
        determinism: Determinism::Deterministic,
        inspectability: Inspectability::Medium,
    },
    ControlPredicateSpec {
        id: "gt",
        summary: "Allows execution while numeric result is greater than x",
        params: &[ParamSpec {
            name: "x",
            param_type: "number",
            required: false,
            description: "Threshold. Positional form also allowed.",
        }],
        determinism: Determinism::Deterministic,
        inspectability: Inspectability::Medium,
    },
    ControlPredicateSpec {
        id: "contains",
        summary: "Allows execution while string result contains the provided token",
        params: &[ParamSpec {
            name: "s",
            param_type: "string",
            required: false,
            description: "Substring token. Positional form also allowed.",
        }],
        determinism: Determinism::Deterministic,
        inspectability: Inspectability::Medium,
    },
    ControlPredicateSpec {
        id: "internal",
        summary: "Delegates the decision to host-provided internal logic",
        params: &[],
        determinism: Determinism::HostDefined,
        inspectability: Inspectability::Low,
    },
];

// ---------------------------------------------------------------------------
// Operator Families
// ---------------------------------------------------------------------------

pub const FAMILIES: &[FamilySpec] = &[
    FamilySpec { id: "core", index_ranges: &["0"], summary: "Identity and runtime support operators" },
    FamilySpec { id: "arithmetic", index_ranges: &["1-19"], summary: "Numeric transformations over the current result" },
    FamilySpec { id: "boolean", index_ranges: &["20-23"], summary: "Boolean transformations over the current result" },
    FamilySpec { id: "comparison", index_ranges: &["24-31"], summary: "Comparison operators returning Boolean results" },
    FamilySpec { id: "bitwise", index_ranges: &["40-45"], summary: "Bitwise numeric transformations" },
    FamilySpec { id: "string", index_ranges: &["5-7", "50-59"], summary: "String transformations and string predicates" },
    FamilySpec { id: "array", index_ranges: &["8-9", "80-85"], summary: "Tokenization, array access, and array structural operators" },
    FamilySpec { id: "serialization", index_ranges: &["110-111"], summary: "JSON serialization and parsing" },
    FamilySpec { id: "object", index_ranges: &["112-115"], summary: "Object inspection and object mutation helpers" },
    FamilySpec { id: "morphism", index_ranges: &["150-199"], summary: "Cross-domain type transformations and structural evolution." },
    FamilySpec { id: "matrix", index_ranges: &["200-249"], summary: "Linear algebra and grid transformations." },
];

// ---------------------------------------------------------------------------
// Shared Context Arg Slices
// ---------------------------------------------------------------------------

const ARG_NUM_REQ: &[ContextArgSpec] = &[ContextArgSpec { name: "arg", arg_type: "number", required: true, description: "" }];
const ARG_NUM_OPT: &[ContextArgSpec] = &[ContextArgSpec { name: "arg", arg_type: "number", required: false, description: "" }];
const ARG_INT_REQ: &[ContextArgSpec] = &[ContextArgSpec { name: "arg", arg_type: "integer", required: true, description: "" }];
const ARG_STR_REQ: &[ContextArgSpec] = &[ContextArgSpec { name: "arg", arg_type: "string", required: true, description: "" }];
const ARG_STR_SEP: &[ContextArgSpec] = &[ContextArgSpec { name: "arg", arg_type: "string", required: false, description: "The separator used for joining" }];
const ARG_ANY_REQ: &[ContextArgSpec] = &[ContextArgSpec { name: "arg", arg_type: "any", required: true, description: "" }];
const ARGS_REPLACE: &[ContextArgSpec] = &[ContextArgSpec { name: "args", arg_type: "array", required: true, description: "Expected shape: [from, to]" }];
const ARGS_SLICE: &[ContextArgSpec] = &[ContextArgSpec { name: "args", arg_type: "array", required: true, description: "Expected shape: [start, end?]" }];
const ARGS_KV: &[ContextArgSpec] = &[ContextArgSpec { name: "args", arg_type: "array", required: true, description: "Expected shape: [key, value]" }];
const ARGS_ROWS_COLS: &[ContextArgSpec] = &[ContextArgSpec { name: "args", arg_type: "array", required: false, description: "[rows, cols]" }];

// ---------------------------------------------------------------------------
// Operators Table
// ---------------------------------------------------------------------------

pub const OPERATORS: &[OperatorSpec] = &[
    // Core
    OperatorSpec { index: 0, name: "nop", family: "core", summary: "Returns the result unchanged", description: "", input_kind: "any", output_kind: "same_as_input", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },

    // Arithmetic (1..=4, 10..=19)
    OperatorSpec { index: 1, name: "add1", family: "arithmetic", summary: "Adds 1 to the numeric result", description: "", input_kind: "number", output_kind: "number", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 2, name: "sub1", family: "arithmetic", summary: "Subtracts 1 from the numeric result", description: "", input_kind: "number", output_kind: "number", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 3, name: "mul2", family: "arithmetic", summary: "Multiplies the numeric result by 2", description: "", input_kind: "number", output_kind: "number", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 4, name: "div2", family: "arithmetic", summary: "Divides the numeric result by 2", description: "", input_kind: "number", output_kind: "number", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },

    // String (5..=7)
    OperatorSpec { index: 5, name: "reverse", family: "string", summary: "Reverses the string representation of the result", description: "", input_kind: "string_like", output_kind: "string", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 6, name: "upper", family: "string", summary: "Converts the string representation of the result to uppercase", description: "", input_kind: "string_like", output_kind: "string", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 7, name: "lower", family: "string", summary: "Converts the string representation of the result to lowercase", description: "", input_kind: "string_like", output_kind: "string", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },

    // Array (8..=9)
    OperatorSpec { index: 8, name: "tokenize_ws", family: "array", summary: "Splits the string representation of the result on whitespace", description: "", input_kind: "string_like", output_kind: "array_of_strings", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 9, name: "join_empty", family: "array", summary: "Joins an array into a string using an empty separator", description: "", input_kind: "array", output_kind: "string", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },

    // Arithmetic (10..=19)
    OperatorSpec { index: 10, name: "add_arg", family: "arithmetic", summary: "Adds context.arg to the numeric result", description: "", input_kind: "number", output_kind: "number", context_args: ARG_NUM_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 11, name: "sub_arg", family: "arithmetic", summary: "Subtracts context.arg from the numeric result", description: "", input_kind: "number", output_kind: "number", context_args: ARG_NUM_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 12, name: "mul_arg", family: "arithmetic", summary: "Multiplies the numeric result by context.arg", description: "", input_kind: "number", output_kind: "number", context_args: ARG_NUM_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 13, name: "div_arg", family: "arithmetic", summary: "Divides the numeric result by context.arg", description: "", input_kind: "number", output_kind: "number", context_args: ARG_NUM_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 14, name: "mod_arg", family: "arithmetic", summary: "Computes numeric result modulo context.arg", description: "", input_kind: "number", output_kind: "number", context_args: ARG_NUM_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 15, name: "neg", family: "arithmetic", summary: "Negates the numeric result", description: "", input_kind: "number", output_kind: "number", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 16, name: "abs", family: "arithmetic", summary: "Applies absolute value to the numeric result", description: "", input_kind: "number", output_kind: "number", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 17, name: "floor", family: "arithmetic", summary: "Applies Math.floor to the numeric result", description: "", input_kind: "number", output_kind: "number", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 18, name: "ceil", family: "arithmetic", summary: "Applies Math.ceil to the numeric result", description: "", input_kind: "number", output_kind: "number", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 19, name: "round", family: "arithmetic", summary: "Applies Math.round to the numeric result", description: "", input_kind: "number", output_kind: "number", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },

    // Boolean (20..=23)
    OperatorSpec { index: 20, name: "not", family: "boolean", summary: "Returns logical negation of the result", description: "", input_kind: "any", output_kind: "boolean", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 21, name: "and_arg", family: "boolean", summary: "Logical AND between Boolean(result) and Boolean(context.arg)", description: "", input_kind: "any", output_kind: "boolean", context_args: ARG_ANY_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 22, name: "or_arg", family: "boolean", summary: "Logical OR between Boolean(result) and Boolean(context.arg)", description: "", input_kind: "any", output_kind: "boolean", context_args: ARG_ANY_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 23, name: "xor_arg", family: "boolean", summary: "Logical exclusive OR between Boolean(result) and Boolean(context.arg)", description: "", input_kind: "any", output_kind: "boolean", context_args: ARG_ANY_REQ, determinism: Determinism::Deterministic, side_effects: false },

    // Comparison (24..=31)
    OperatorSpec { index: 24, name: "eq_arg", family: "comparison", summary: "Numeric equality comparison with context.arg", description: "", input_kind: "number", output_kind: "boolean", context_args: ARG_NUM_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 25, name: "neq_arg", family: "comparison", summary: "Numeric inequality comparison with context.arg", description: "", input_kind: "number", output_kind: "boolean", context_args: ARG_NUM_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 26, name: "lt_arg", family: "comparison", summary: "Returns true when numeric result is less than context.arg", description: "", input_kind: "number", output_kind: "boolean", context_args: ARG_NUM_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 27, name: "lte_arg", family: "comparison", summary: "Returns true when numeric result is less than or equal to context.arg", description: "", input_kind: "number", output_kind: "boolean", context_args: ARG_NUM_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 28, name: "gt_arg", family: "comparison", summary: "Returns true when numeric result is greater than context.arg", description: "", input_kind: "number", output_kind: "boolean", context_args: ARG_NUM_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 29, name: "gte_arg", family: "comparison", summary: "Returns true when numeric result is greater than or equal to context.arg", description: "", input_kind: "number", output_kind: "boolean", context_args: ARG_NUM_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 30, name: "is_null", family: "comparison", summary: "Returns true when result is null or undefined", description: "", input_kind: "any", output_kind: "boolean", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 31, name: "is_not_null", family: "comparison", summary: "Returns true when result is neither null nor undefined", description: "", input_kind: "any", output_kind: "boolean", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },

    // Bitwise (40..=45)
    OperatorSpec { index: 40, name: "bit_and_arg", family: "bitwise", summary: "Bitwise AND between numeric result and context.arg", description: "", input_kind: "integer", output_kind: "integer", context_args: ARG_INT_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 41, name: "bit_or_arg", family: "bitwise", summary: "Bitwise OR between numeric result and context.arg", description: "", input_kind: "integer", output_kind: "integer", context_args: ARG_INT_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 42, name: "bit_xor_arg", family: "bitwise", summary: "Bitwise XOR between numeric result and context.arg", description: "", input_kind: "integer", output_kind: "integer", context_args: ARG_INT_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 43, name: "bit_not", family: "bitwise", summary: "Bitwise NOT of the numeric result", description: "", input_kind: "integer", output_kind: "integer", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 44, name: "shl_arg", family: "bitwise", summary: "Shifts numeric result left by context.arg bits", description: "", input_kind: "integer", output_kind: "integer", context_args: ARG_INT_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 45, name: "shr_arg", family: "bitwise", summary: "Shifts numeric result right by context.arg bits", description: "", input_kind: "integer", output_kind: "integer", context_args: ARG_INT_REQ, determinism: Determinism::Deterministic, side_effects: false },

    // String (50..=59)
    OperatorSpec { index: 50, name: "concat_arg", family: "string", summary: "Concatenates context.arg to the string representation of the result", description: "", input_kind: "string_like", output_kind: "string", context_args: ARG_ANY_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 51, name: "trim", family: "string", summary: "Trims surrounding whitespace from the string representation of the result", description: "", input_kind: "string_like", output_kind: "string", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 52, name: "strlen", family: "string", summary: "Returns the length of the string representation of the result", description: "", input_kind: "string_like", output_kind: "number", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 53, name: "contains_arg", family: "string", summary: "Returns true when the string representation of the result contains context.arg", description: "", input_kind: "string_like", output_kind: "boolean", context_args: ARG_STR_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 54, name: "starts_with_arg", family: "string", summary: "Returns true when the string representation of the result starts with context.arg", description: "", input_kind: "string_like", output_kind: "boolean", context_args: ARG_STR_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 55, name: "ends_with_arg", family: "string", summary: "Returns true when the string representation of the result ends with context.arg", description: "", input_kind: "string_like", output_kind: "boolean", context_args: ARG_STR_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 56, name: "replace_args", family: "string", summary: "Replaces all occurrences of args[0] by args[1] in the string representation of the result", description: "", input_kind: "string_like", output_kind: "string", context_args: ARGS_REPLACE, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 57, name: "slice_args", family: "string", summary: "Slices the string representation of the result using args[0] and optional args[1]", description: "", input_kind: "string_like", output_kind: "string", context_args: ARGS_SLICE, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 58, name: "pad_start_arg", family: "string", summary: "Left-pads the string representation of the result with spaces until reaching context.arg length", description: "", input_kind: "string_like", output_kind: "string", context_args: ARG_NUM_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 59, name: "pad_end_arg", family: "string", summary: "Right-pads the string representation of the result with spaces until reaching context.arg length", description: "", input_kind: "string_like", output_kind: "string", context_args: ARG_NUM_REQ, determinism: Determinism::Deterministic, side_effects: false },

    // Array (80..=85)
    OperatorSpec { index: 80, name: "split_arg", family: "array", summary: "Splits the string representation of the result using context.arg as separator", description: "", input_kind: "string_like", output_kind: "array", context_args: ARG_STR_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 81, name: "join_arg", family: "array", summary: "Joins an array using context.arg as separator", description: "", input_kind: "array", output_kind: "string", context_args: ARG_STR_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 82, name: "array_length", family: "array", summary: "Returns the length of an array", description: "", input_kind: "array", output_kind: "number", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 83, name: "array_get_arg", family: "array", summary: "Returns the array element at index context.arg", description: "", input_kind: "array", output_kind: "any", context_args: ARG_INT_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 84, name: "array_push_arg", family: "array", summary: "Returns a new array with context.arg appended", description: "", input_kind: "array", output_kind: "array", context_args: ARG_ANY_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 85, name: "array_flat", family: "array", summary: "Flattens an array by one level using Array.prototype.flat", description: "", input_kind: "array", output_kind: "array", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },

    // Serialization (110..=111)
    OperatorSpec { index: 110, name: "json_stringify", family: "serialization", summary: "Serializes the result to a JSON string", description: "", input_kind: "json_value", output_kind: "string", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 111, name: "json_parse", family: "serialization", summary: "Parses the string representation of the result as JSON", description: "", input_kind: "string", output_kind: "json_value", context_args: &[], determinism: Determinism::DeterministicIfValidJson, side_effects: false },

    // Object (112..=115)
    OperatorSpec { index: 112, name: "object_get_arg", family: "object", summary: "Returns result[context.arg] from an object", description: "", input_kind: "object", output_kind: "any", context_args: ARG_STR_REQ, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 113, name: "object_set_args", family: "object", summary: "Returns a shallow copy of the object with args[0] set to args[1]", description: "", input_kind: "object", output_kind: "object", context_args: ARGS_KV, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 114, name: "object_keys", family: "object", summary: "Returns Object.keys(result)", description: "", input_kind: "object", output_kind: "array_of_strings", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 115, name: "object_values", family: "object", summary: "Returns Object.values(result)", description: "", input_kind: "object", output_kind: "array", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },

    // Morphism (150..=190)
    OperatorSpec { index: 150, name: "num_to_string", family: "morphism", summary: "Cast Number to String", description: "", input_kind: "number", output_kind: "string", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 156, name: "num_to_matrix", family: "morphism", summary: "Wraps a number into a 1x1 matrix", description: "", input_kind: "number", output_kind: "matrix", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 160, name: "string_to_num", family: "morphism", summary: "Parse String to Number", description: "", input_kind: "string", output_kind: "number", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 170, name: "array_to_string", family: "morphism", summary: "Join Array into String", description: "", input_kind: "array", output_kind: "string", context_args: ARG_STR_SEP, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 174, name: "array_to_matrix", family: "morphism", summary: "Reshapes an array into a matrix using context.args [r, c]", description: "", input_kind: "array", output_kind: "matrix", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 175, name: "matrix_to_array", family: "morphism", summary: "Flattens a matrix into a 1D array", description: "", input_kind: "matrix", output_kind: "array", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 180, name: "bool_to_num", family: "morphism", summary: "Cast Boolean to 1 or 0", description: "", input_kind: "boolean", output_kind: "number", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 190, name: "morph_trailer", family: "morphism", summary: "Evolutionary morphism: Updates the (H|LIST|DATA) structure", description: "Takes current state and returns a new Triple. Used for dynamic program updates based on TTL or result signals.", input_kind: "any", output_kind: "trailer", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },

    // Matrix (200..=209)
    OperatorSpec { index: 200, name: "matrix_add", family: "matrix", summary: "Element-wise matrix addition", description: "", input_kind: "matrix", output_kind: "matrix", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 201, name: "matrix_sub", family: "matrix", summary: "Element-wise matrix subtraction", description: "", input_kind: "matrix", output_kind: "matrix", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 202, name: "matrix_dot", family: "matrix", summary: "Matrix multiplication (dot product)", description: "Standard dot product. Requires columns of A to match rows of B.", input_kind: "matrix", output_kind: "matrix", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 203, name: "matrix_transpose", family: "matrix", summary: "Matrix transposition", description: "", input_kind: "matrix", output_kind: "matrix", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 204, name: "matrix_scale", family: "matrix", summary: "Scalar multiplication", description: "", input_kind: "matrix", output_kind: "matrix", context_args: ARG_NUM_OPT, determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 208, name: "matrix_flatten", family: "matrix", summary: "Flatten matrix to array", description: "", input_kind: "matrix", output_kind: "array", context_args: &[], determinism: Determinism::Deterministic, side_effects: false },
    OperatorSpec { index: 209, name: "matrix_reshape", family: "matrix", summary: "Reshape array to matrix", description: "", input_kind: "array", output_kind: "matrix", context_args: ARGS_ROWS_COLS, determinism: Determinism::Deterministic, side_effects: false },
];

// ---------------------------------------------------------------------------
// Zero-Allocation Lookup Helpers
// ---------------------------------------------------------------------------

pub fn get_operator(index: u32) -> Option<&'static OperatorSpec> {
    OPERATORS.iter().find(|op| op.index == index)
}

pub fn get_control(id: &str) -> Option<&'static ControlPredicateSpec> {
    CONTROL_PREDICATES.iter().find(|c| c.id == id)
}

pub fn get_family(id: &str) -> Option<&'static FamilySpec> {
    FAMILIES.iter().find(|f| f.id == id)
}