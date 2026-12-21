//! Host proof for the Phase 6 grammar path, run through the
//! shipped code on both sides: the GBNF grammar comes from
//! pa-tools-chat (`build_gbnf`, the same builder the app hands
//! to the local provider), generation runs through pa-inference
//! (`generate_with_grammar`, the same session entry the bridge
//! calls), the streamed pieces pass through pa-inference's
//! ThinkFilter exactly as the bridge passes them, and the
//! visible reply is checked with pa-tools-chat's
//! `parse_call_envelope`, the same parser the provider uses.
//! The proof passes when the constrained reply parses as one
//! well-formed tool call.
//!
//! Build and run (from the repo root):
//!   PA_LLAMA_LIB_DIR=$HOME/workspace/phone-agent-rust/build/llama-host/bin \
//!   cargo build -p pa-android-core --features proofs \
//!     --example tools_grammar_proof
//!   LD_LIBRARY_PATH=$HOME/workspace/phone-agent-rust/build/llama-host/bin \
//!   ./target/debug/examples/tools_grammar_proof <model.gguf>

use pa_config::Settings;
use pa_inference::{Session, ThinkFilter};
use pa_tools_chat::grammar::{build_gbnf, parse_call_envelope, EnvelopeParse};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let model = args.get(1).map(String::as_str).unwrap_or("");
    if model.is_empty() {
        eprintln!("usage: tools_grammar_proof <model.gguf>");
        std::process::exit(64);
    }
    let names: Vec<String> = ["calculate", "datetime", "get_time"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let grammar = build_gbnf(&names);
    println!(
        "grammar built for {} tools, {} bytes",
        names.len(),
        grammar.len()
    );

    // Mirror the shipped prompt shape exactly: the tool
    // instruction rides the system slot (the same words
    // LocalProvider.TOOL_INSTRUCTION uses, plus one tool line in
    // its format), and the user turn is a plain request.
    let mut settings = Settings::default();
    settings.system_prompt = "You can call one tool by replying with only \
        this JSON: {\"tool_call\": {\"name\": \"<name>\", \"arguments\": \
        {...}}}. Otherwise answer in plain text.\nTool: calculate - \
        Evaluate an arithmetic expression. Arguments: expression"
        .to_string();
    let step = |s: &str| eprintln!("step: {s}");
    let mut session = match Session::load(model, &settings, &step) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("TOOLS GRAMMAR PROOF FAIL: load: {e}");
            std::process::exit(1);
        }
    };
    let prompt = "Use the calculate tool to work out 19 * 23 + 5. \
        Do not think out loud and do not explain: reply with the \
        tool call only.";
    // The bridge passes every streamed piece through a
    // ThinkFilter before the provider sees it, so the text the
    // provider parses never contains the think block. Mirror
    // that here: filter the pieces, then parse what is left.
    let mut filter = ThinkFilter::new();
    let mut generated: Vec<u8> = Vec::new();
    let ok = session.generate_with_grammar(
        prompt.as_bytes(),
        128,
        &settings,
        Some(&grammar),
        &step,
        &mut |piece: &[u8]| generated.extend_from_slice(&filter.feed(piece)),
    );
    generated.extend_from_slice(&filter.flush());
    let reply = String::from_utf8_lossy(&generated).trim().to_owned();
    println!("visible reply: {reply}");
    if !ok {
        eprintln!("TOOLS GRAMMAR PROOF FAIL: generate returned false");
        std::process::exit(1);
    }
    match parse_call_envelope(&reply) {
        EnvelopeParse::Call { name, arguments } => {
            println!("parsed call: {name} with arguments {arguments}");
            println!("TOOLS GRAMMAR PROOF OK");
        }
        EnvelopeParse::NotACall => {
            eprintln!("TOOLS GRAMMAR PROOF FAIL: reply was not a call");
            std::process::exit(1);
        }
        EnvelopeParse::Malformed(reason) => {
            eprintln!("TOOLS GRAMMAR PROOF FAIL: malformed call: {reason}");
            std::process::exit(1);
        }
    }
}
