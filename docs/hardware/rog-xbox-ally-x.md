# ROG Xbox Ally X (2025)

Handheld Windows PC, the current top of the Ally line. Checked from
ASUS and Microsoft spec pages on 2026-12-15.

- Chip: AMD Ryzen AI Z2 Extreme (Zen 5 and 5c cores, RDNA 3.5
  graphics with 16 compute units, XDNA NPU rated up to 50 TOPS)
- RAM: 24 GB LPDDR5X-8000, memory pipe 128 GB/s
- Storage: 1 TB NVMe, Battery: 80 Wh
- Price at check: $999.99

## What it pushes

Same class as the ROG Ally X (2024) with a faster pipe and newer
graphics: 14B at Q4 comfortably, 20B class mixture-of-experts models,
and the 35B-A3B class at low-bit builds. Expect a step above the
Ally X numbers on its page; treat any exact figure as an estimate
until a run on this exact device is recorded here.

## Notes

- The NPU's 50 TOPS is a spec-sheet number. Mainline llama.cpp does
  not use AMD's XDNA NPU on Windows handhelds today; the graphics
  path is where the speed is.
