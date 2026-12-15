# ROG Ally X (2024)

Handheld Windows PC. Not a console: stock llama.cpp, Ollama, and LM
Studio install and run with no jailbreak or sandbox.

- Chip: AMD Ryzen Z1 Extreme, Radeon 780M graphics (RDNA 3)
- RAM: 24 GB LPDDR5X-7500, memory pipe 120 GB/s, shared between CPU
  and graphics; a large share can be assigned to the graphics side
- Battery: 80 Wh

## What it pushes

- Qwen3.5-4B at Q4_K_M: measured 24.76 tok/s on the graphics,
  18.20 tok/s on CPU alone (user-reported runs, December 2026).
- 8B class: estimated 11 to 20 tok/s (memory math, labeled estimate
  by the source).
- 14B at Q4: fits with room to spare, estimated 6 to 11 tok/s.
- gpt-oss-20b at MXFP4 (11.3 GiB of weights): fits, estimated 23 to
  37 tok/s.
- Qwen4-35B-A3B: one user report runs it at 24 tok/s decode with a
  3-bit build, full graphics offload, draft guessing on, 32K context;
  a 4-bit build ran 13 tok/s with experts streamed from the SSD. It
  fits because only about 3B of its parameters wake up per word.

## Notes

- RDNA graphics: the same family the rdna-boosts llama.cpp fork tunes
  for, though the fork's patches were cut for the desktop 7900 XTX
  chip and do not drop straight into the 780M.
- Docked, it works as a small inference server for the house.
