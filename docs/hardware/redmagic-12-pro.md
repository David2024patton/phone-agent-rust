# REDMAGIC 12 Pro

Gaming phone, checked from the maker's page and chip references on
2026-12-15. Product page: https://redmagic.tech/pages/redmagic-12-pro

- Chip: Snapdragon 8 Elite Gen 5 (Qualcomm Oryon cores, Adreno
  graphics)
- RAM: 12 GB or 16 GB LPDDR5X, memory pipe 84.8 GB/s
- Storage: up to 1 TB
- Cooling: dual-loop liquid cooling plus a fan, built to hold speed
  under sustained load

## What it pushes

Speeds below are measured on this chip's family (Snapdragon 8 Elite
phones, PocketPal, Q4_K_M, 4K context), not on this exact phone.

- 4B class: an estimated 18 to 25 tok/s.
- 7B to 8B class: measured 10.4 to 14.1 tok/s on the family.
- 14B at Q4: about 5.8 tok/s on a 16 GB family phone; crashes on a
  12 GB phone for lack of room. The 16 GB model is the one to buy
  for local models.
- Adreno graphics work with llama.cpp's GPU paths, unlike MediaTek.
  GPU offload is real on this device.

## Notes

- Qwen4-35B-A3B (about 28.5 GB at 4 bits) does not fit any version.
- Sustained speed is this phone's real edge over other flagships:
  the cooling holds the clock through a long agent run.
