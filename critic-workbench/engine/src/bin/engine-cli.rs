//! Native test harness for the engine: reads one eval
//! request JSON document from stdin and writes the engine
//! result JSON to stdout. The Go bridge's differential
//! parity test drives this binary against the wazero hosted
//! .wasm and requires byte identical output (spec 2.3).

use std::io::{Read, Write};

fn main() {
    let mut input = Vec::new();
    if std::io::stdin().read_to_end(&mut input).is_err() {
        std::process::exit(2);
    }
    let out = critic_engine::eval_rules_json(&input);
    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    if lock.write_all(&out).is_err() {
        std::process::exit(2);
    }
}
