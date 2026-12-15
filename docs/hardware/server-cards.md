# Server cards (reference scale)

David's own server hardware, here so the portable numbers have
something to be measured against. Spec-sheet bandwidth figures.

| Card | VRAM | Pipe | Role |
| --- | --- | --- | --- |
| AMD Radeon RX 7900 XTX | 24 GB GDDR6 | about 960 GB/s | Main inference card in ubuntu-server |
| NVIDIA RTX 3060 | 12 GB GDDR6 | about 360 GB/s | Overflow card in the same box |

Notes:

- The rdna-boosts llama.cpp fork (David2024patton/llama-cpp-rdna-boosts)
  is tuned for the 7900 XTX. Benched 2026-11-28 against stock
  llama.cpp on a Qwen3.8-27B build: about 33 percent faster
  generation, about 12 percent faster prompt reading.
- The fork's patches are RDNA desktop work. They do not transfer to
  phone chips; the phone build uses current mainline llama.cpp.
- Qwen4-35B-A3B at 4 bits (about 28.5 GB) does not fit the 24 GB
  card whole; it runs there at lower-bit builds or with part of the
  model in system RAM.
