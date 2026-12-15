# Xbox Series X and Series S

The official door exists (Developer Mode, no jailbreak) but the room
behind it is small. Checked 2026-12-15 against the xllama project.

- Hardware on paper: Series X has 16 GB GDDR6 (10 GB at 560 GB/s,
  6 GB at 336 GB/s); Series S has 10 GB.
- What Dev Mode apps actually get: about a 10 GB memory ceiling, a
  measured graphics budget of about 3.8 GB, no dynamic code loading,
  no memory mapping of model files.

## What it pushes (xllama)

- llama.cpp GGUF models on CPU, plus an ONNX path; the project's own
  docs say the graphics path (DirectML) loses to CPU.
- Headline measurement: LFM2.5-350M at 99 tok/s on a Series S. That
  is the class this platform is built for: small models.
- The Dev Mode edition can serve an OpenAI-style API on the local
  network, off by default.

Project: https://github.com/gianlucamazza/xllama

## Verdict

Fine for toy models and experiments. The sandbox, not the silicon,
is the limit, and no setting opens it further.
