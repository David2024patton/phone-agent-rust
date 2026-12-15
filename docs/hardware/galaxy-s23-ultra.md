# Samsung Galaxy S23 Ultra

Chris Robinson's phone. Checked 2026-12-15 against Samsung's own
variant list and spec sheets.

- Chip: Snapdragon 8 Gen 2 for Galaxy (SM8550-AC, up to 3.36 GHz,
  Adreno 740 graphics)
- RAM: 8 GB (256 GB storage) or 12 GB (256, 512 GB, or 1 TB
  storage), LPDDR5X-8533, memory pipe about 68 GB/s

## What it pushes

- 12 GB version: the 9B class is the ceiling (Qwen3.5-9B), the 8B
  class is comfortable. Estimated 8 to 12 tok/s at 8B Q4 from the
  memory math; no run on this exact phone recorded yet.
- 8 GB version: same 4B ceiling as the TCL, but roughly twice the
  pace per word thanks to the wider pipe, an estimated 12 to 18
  tok/s at 4B Q4.
- Adreno graphics work with llama.cpp's GPU paths, and Snapdragon's
  Hexagon NPU has a beta path in some apps (Off Grid AI). This phone
  has offload options the MediaTek TCL does not.

## Which one does Chris have

Storage tells it: 512 GB or 1 TB means 12 GB of RAM. A 256 GB unit
can be either; check Settings, then Device care, then Memory.
