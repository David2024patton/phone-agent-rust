# DRIFT 0.36.74: safetensors local models and the Performance tab (KG14)

## What shipped

Safetensors, in the original's own shape. The original
never loads safetensors in its engine: its native
converter (safetensors_import.cpp in the study clone)
validates a model folder and converts it to GGUF, and
the llama.cpp engine loads the GGUF. Our local engine is
the same llama.cpp, so this release ports that converter
to Rust in core/02-model-store/src/safetensors (header,
config, gguf, convert; one job per file):

- Folder validation in the original's order and wording:
  config.json model_type must be a dense supported
  architecture (qwen2, qwen3, llama, from the named
  setting safetensors_supported_architectures);
  quantization_config and expert counts are refused;
  the tokenizer must be BPE; a chat template must exist
  (tokenizer_config.json or chat_template.jinja).
- Shard parsing with the original's bounds: 64 MiB
  header cap (named setting), F32/F16/BF16 weights only,
  shape and byte-offset validation against the real file,
  duplicate tensor refusal, the fixed and per-layer
  tensor rename map, rotary_emb.inv_freq skipped.
- The GGUF write: GGUF v3, the original's metadata set
  (architecture facts, rope settings including linear
  and yarn scaling, tokenizer vocab, merges, token types,
  special tokens, chat templates), one-dimensional
  tensors written as F32, the llama attention q/k row
  permutation, and the llama3 rope frequency tensor.
- The shell side: the Explore Safetensors sub-tab offers
  a folder import (document tree pick, flat copy into
  the app folder), asks Rust for the plan, checks free
  storage against the plan's storage need (source times
  the named multiple, 3), converts on a worker thread,
  and registers the converted GGUF through UserModels,
  so it lands under My models and in the chat picker.
  The hub search safetensors single-file pick stays
  refused, with corrected wording: one file lacks the
  companions conversion needs, so the folder import or
  a GGUF is the way in.
- Settings in core/01-config: safetensors_enabled,
  safetensors_supported_architectures,
  safetensors_header_max_bytes, safetensors_max_vocab,
  safetensors_output_bytes_per_parameter,
  safetensors_storage_multiple. Diagnostics log counts
  and shapes only, never tensor or tokenizer content.

The Performance tab, in the original's content shape
(LocalPerformanceSection and DeviceTelemetry in the
study clone), as its own Java module (PerfTab.java):

- Device header with the Live line; Memory card with
  the percent in use, available and total, the
  available-memory history line (30 samples, reset
  after a 4 second gap), unused RAM from /proc/meminfo,
  and the app's own PSS; Storage card with available,
  total, and percent in use; CPU card with the chipset,
  core count, online cores, system and app CPU percent
  from /proc/stat, and per-core current and max clocks;
  GPU card with the EGL renderer, vendor, and version;
  Thermal card with the PowerManager thermal status,
  battery temperature, and battery percent; Local
  engine card with the current model; More specs
  expander with vendor, board, ABI, Android version,
  and uptime. Sampling runs on the named interval
  (perf_sample_interval_ms, 2 seconds) while the tab
  is open and stops on tab switch or destroy.

## Deliberate differences and honest gaps

- No Q4_K_M quantize step. The original quantizes its
  F16 intermediate to Q4_K_M with llama_model_quantize;
  our engine path has no quantizer yet, so the converted
  file is the F16 GGUF itself. It loads in the same
  engine and carries the same weights, at about twice
  the bytes of the Q4 file (the plan estimate uses the
  named output bytes-per-parameter setting, 2.0, so the
  number shown is the number the file really takes).
  The Safetensors tab says this on its face. Closing
  this gap is a quantizer port, not a wording change.
- The Benchmark button is a labeled slot. It follows
  the original's rule (disabled until a model is
  downloaded, with the download-first hint), but our
  engine path has no benchmark harness, so a tap says
  exactly that instead of running a fake measurement.
- The NPU card reports no accelerators. The original
  reads the NNAPI driver list through a small native
  helper; this build has no such helper, and plain
  Android reads do not expose the list, so the card
  says none are reported rather than guessing.
- The GPU engine row reads Not installed, which is
  true: our engine build is CPU-only, the same fact the
  My models GPU preview slot already states.
- Hub safetensors downloads do not convert. A hub pick
  is a single file; conversion needs the whole folder.
  The refusal wording now points at the folder import.

## Proof

- Rust unit tests in the safetensors module: the rename
  map, header validation (dtype and offsets), the tiny
  qwen2 fixture end-to-end conversion (GGUF magic,
  metadata, tensor names, chat template in the output),
  the unsupported-architecture refusal, and the missing
  chat template refusal. Half-float conversion checks
  in the gguf module.
- Gates and emulator proof are recorded in the lane
  landing note and the PR receipts comment; anything the
  emulator cannot prove is listed there as PHONE-PROOF
  with exact end-test steps.
- Emulator proof (harness74, port 6004, dumpsys
  versionCode 117 verified before captures; captures
  app-captures/captures/74-1 through 74-6): the
  Performance tab renders real values on the emulator
  (device header and Live line, Memory 40 percent in
  use with 1.5 GB available of 2.6 GB total, Storage,
  the Benchmark button, CPU ranchu with 4 cores and a
  3.9 percent system reading, the GPU card and its Not
  installed engine state, the Neural accelerators card
  reporting none, Thermal None with 25.0 C battery and
  100 percent charge, Local engine No model loaded,
  and the Device specs expander with real Build
  values). The Safetensors tab renders its explanation
  and the honest F16 note, and the full import flow
  ran on the emulator: a tiny qwen2 fixture folder
  (the same shape as the Rust test fixture) was picked
  through the system folder picker, planned (arch
  qwen2, 2 tensors, 20 parameters), converted on the
  device to a 1,328 byte GGUF v3 file, and registered
  in My models as safetensors-model; the app diag log
  carries the plan, convert, and register lines.

## PHONE-PROOF owed

- Convert a real safetensors model folder on a physical
  phone (David's TCL): pick the folder of a small dense
  Qwen model (for example SmolLM2-135M-Instruct's repo
  folder with config.json, tokenizer.json, and
  model.safetensors), watch it convert, then open a chat
  on the converted model and confirm it answers. The
  emulator proof covers the tab, the import flow, and a
  fixture conversion; a real model's size, conversion
  time, and load are the phone-only facts.
