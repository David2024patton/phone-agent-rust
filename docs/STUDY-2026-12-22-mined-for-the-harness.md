# STUDY: mined for the harness, 2026-12-22

Status: study material, not a build order. David dumped seven
links in the Inference room on 2026-12-22 and asked what can
be taken out of them for our own harness. The Inference room
read them all and mined the list below. David has not picked
which pieces land; nothing here is approved work. When he
picks a piece, it moves into the plan as a step or a phase.

Sources: magnitudedev/magnitude (open source inference
engine), BitterSecurity/Decepticon (autonomous red team
agent), zed-industries/gpui (Rust GPU UI framework), the ASQ
problem-solving canon (asq.org), Aikido SAST (aikido.dev),
and two YouTube videos (titles only verified). The
one-folder video was validation only: the one folder of
skills and standing context is already this harness's
architecture, so it contributes no new piece.

## From Magnitude (inference engine)

- Expert prefetch prediction: predict and prefetch experts
  SSD to RAM to VRAM before the GPU asks.
- Flexing KV memory that shrinks when sessions idle.
- A shared prefix cache across concurrent agents.
- Per-model speculative decoding drafter pairing.
- A machine profiler that recommends models before
  download. This one fits David's preflight rule directly:
  state what the machine can run before anything is fetched.

Where they would land: the local inference engine's future
and the server side (Phase 14 country), except the profiler,
which belongs with the model library.

## From Decepticon (red team agent)

- The OPPLAN pattern: an operator-approved plan document
  the execution orchestrator owns before any run.
- Two-plane isolation, management plane versus sandbox
  plane, as the tool fencing shape.
- Persistent interactive shells via tmux with prompt
  detection, so interactive tools get follow-up commands.
- The harness exposing itself as an MCP server.
- Specialist workloads spawned on demand only when the
  orchestrator calls for them.
- Plan mode producing planning documents alongside a
  read-only rules-of-engagement file.

Where they would land: plan mode and the approvals fencing
(the two planes rhyme with the ladder and the BLOCKED
floor), the Bash tool's limits (persistent shells), and a
sibling of Phase 15 (the harness as an MCP server, next to
the local API).

## From GPUI (Rust GPU UI)

- The entity and context state model, and virtualized
  lists, for any future Rust desktop face.
- Pre-1.0 with breaking changes. Watch item only.

## From ASQ (problem-solving canon)

- A failure taxonomy for retries, three causes: the plan
  was poorly executed, the wrong solution was developed,
  the wrong cause was attacked. A failed run gets
  classified before any retry is allowed.
- The A3 shape for run summaries: problem, cause,
  corrective action, proof.
- The sustain step: a later check that a fix stayed fixed.

Where they would land: the agent loop's retry handling
(classify first, then retry, which sharpens the Phase 16
loop-back), the Work summary's shape, and the proof habits
the dataset archive already keeps by hand.

## From Aikido (SAST)

- Scan at creation: a fast static scan (secrets, injection
  patterns) hooked into the Write and Edit path itself
  rather than a later audit.
- Severity adjusted by context, internet-facing or not.
- Fix suggestions carrying confidence levels.

Where it would land: the workspace tool family, as a
deterministic check at the moment of the write. It also
fits Phase 16's first layer: a scan finding is a code
check, zero model tokens.
