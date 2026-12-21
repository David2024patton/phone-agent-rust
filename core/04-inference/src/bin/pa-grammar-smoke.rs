//! Host grammar smoke harness for pa-inference: loads the real
//! model file through the Rust session, runs one turn through
//! `generate_with_grammar` with a tiny GBNF grammar that only
//! allows the literals "yes" and "no", and asserts the reply is
//! one of them. Prints GRAMMAR SMOKE OK on success.
//!
//! Build (from the repo root):
//!   PA_LLAMA_LIB_DIR=$HOME/workspace/phone-agent-rust/build/llama-host/bin \
//!   cargo build -p pa-inference --features smoke --bin pa-grammar-smoke
//! Run:
//!   LD_LIBRARY_PATH=$HOME/workspace/phone-agent-rust/build/llama-host/bin \
//!   ./target/debug/pa-grammar-smoke <model.gguf> [prompt] [grammar]
//!
//! The optional grammar argument swaps in another GBNF grammar
//! (for example a broken one, to watch the step refuse).

use pa_config::Settings;
use pa_inference::Session;

const GRAMMAR: &str = "root ::= \"yes\" | \"no\"";
const ALLOWED: [&str; 2] = ["yes", "no"];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let model = args.get(1).map(String::as_str).unwrap_or("");
    let prompt = args
        .get(2)
        .map(String::as_str)
        .unwrap_or("Answer with one word: is the sky blue?");
    let grammar = args.get(3).map(String::as_str).unwrap_or(GRAMMAR);
    if model.is_empty() {
        eprintln!("usage: pa-grammar-smoke <model.gguf> [prompt]");
        std::process::exit(64);
    }
    let settings = Settings::default();
    let step = |s: &str| eprintln!("step: {s}");
    let mut session = match Session::load(model, &settings, &step) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("GRAMMAR SMOKE FAIL: load: {e}");
            std::process::exit(1);
        }
    };
    let mut generated: Vec<u8> = Vec::new();
    let ok = session.generate_with_grammar(
        prompt.as_bytes(),
        16,
        &settings,
        Some(grammar),
        &step,
        &mut |piece: &[u8]| generated.extend_from_slice(piece),
    );
    let reply = String::from_utf8_lossy(&generated).trim().to_owned();
    println!("reply: {reply}");
    if ok && ALLOWED.contains(&reply.as_str()) {
        println!("GRAMMAR SMOKE OK");
    } else {
        eprintln!("GRAMMAR SMOKE FAIL: generate ok={ok}, reply={reply:?}");
        std::process::exit(1);
    }
}
