//! Module 31-subagents: subagents as tools (parity items
//! KG26 and U6).
//!
//! Four small tools the agent loop can call: `task`
//! spawns a child agent run with its own context and
//! returns only the child's final answer; the three
//! control tools (subagent_status, subagent_wait,
//! subagent_stop) watch and stop this run's delegates.
//! The shape is the original's: spawning is read-only,
//! the child sees none of the parent conversation, the
//! child cannot ask questions or spawn further
//! subagents, and background delegates are read-only and
//! gated by their own switch.
//!
//! The child run is a real run with a real record: the
//! record carries the parent link (`parent_run_id`), the
//! child's model and provider, its step tail, and its
//! ending word, and it persists across process death,
//! with a still-active record detected interrupted on
//! load. There is no step cap and no run time limit
//! anywhere in this crate: a child ends finished,
//! failed, stopped, or detected interrupted, never
//! killed by a clock. The one timed call, subagent_wait,
//! caps only its own waiting.
//!
//! U6 rides here: the global subagent model override
//! (a provider id plus a model in the named settings)
//! wins for every child, and a task call's own `model`
//! argument is resolved against the provider's catalog
//! by the matcher in model.rs, ported from the
//! original's SubagentModelResolver.
//!
//! A child acts through the parent run's own tool
//! registry and classifications, so it holds exactly
//! the tools and classes the parent holds, minus the
//! exclusions in contract.rs, and never more. Inner
//! calls the child's shape refuses come back as plain
//! tool results the child can read.
//!
//! Debugging, linting, and telemetry are built in from
//! birth: every outcome carries plain diag lines (event
//! names, counts, and child run ids only, never a
//! prompt, a reply, or chat content) for the shell to
//! write to the diag log, and the diag module names the
//! Beacon pulse events (pulse.itak.live/pulse) the shell
//! emits for this family. The wiring lives in app-core's
//! subagent_jni, against the landed pa-config settings.

pub mod child;
pub mod config;
pub mod contract;
pub mod diag;
pub mod door;
pub mod model;
pub mod redact;
pub mod runs;
pub mod tools;

pub use child::{run_child, ChildJob, ChildOutcome, InnerTools};
pub use config::SubagentsConfig;
pub use contract::{is_subagent_tool, spec_for, ToolSpec, TOOL_FAMILY, TOOL_SPECS};
pub use door::{ChatDoor, DoorCall, DoorReply};
pub use model::{choose_model, match_model, ModelChoice, ModelResolution, ModelResolver};
pub use runs::{ChildRun, ChildStatus, FileStore, MemoryStore, RunStore, Runs};
pub use tools::{run_tool, tool_definitions, SubagentToolOutcome, ToolContext};
