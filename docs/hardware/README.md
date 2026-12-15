# Hardware fit reference

What each device can actually push for local model inference, checked
2026-12-15. Every number carries its source class: measured on the
device, measured on the same chip family, estimated from the memory
math, or spec sheet. Estimates are labeled estimates. Nothing here is
copied from marketing copy without a check behind it.

## How to read a device page

Two numbers decide almost everything:

- **RAM** decides the biggest model that fits. The model file, its
  context cache, and the app all live in the same pool.
- **Memory bandwidth** (the pipe, in GB/s) decides the speed. A model
  reads its own weight bytes once per word it writes, so words per
  second is roughly the pipe divided by the model size, times how
  well the engine uses the pipe.

Cooling decides how long the speed lasts. Phones slow down when hot;
a device built to shed heat holds its speed through a long agent run.

## Summary

| Device | RAM | Pipe | Ceiling | Lock-in |
| --- | --- | --- | --- | --- |
| [TCL NXTPAPER 70 Pro](tcl-nxtpaper-70-pro.md) | 8 GB | about 34 GB/s | 4B Q4 | None, normal Android |
| [Galaxy S23 Ultra](galaxy-s23-ultra.md) | 8 GB (Chris's; 12 GB exists) | about 68 GB/s | 4B Q4 on Chris's | None, normal Android |
| [REDMAGIC 12 Pro](redmagic-12-pro.md) | 12 or 16 GB | 84.8 GB/s | 14B Q4 (16 GB model) | None, normal Android |
| [ROG Ally X](rog-ally-x.md) | 24 GB | 120 GB/s | 14B Q4, 20B MoE | None, full Windows PC |
| [ROG Xbox Ally X](rog-xbox-ally-x.md) | 24 GB | 128 GB/s | 14B Q4, 20B MoE | None, full Windows PC |
| [PS5](ps5.md) | 16 GB, 11.4 usable | 448 GB/s | 14B Q4 | Jailbreak required |
| [Xbox Series X and S](xbox-series.md) | about 10 GB sandbox | n/a | Small models | Official Dev Mode sandbox |
| [Server cards](server-cards.md) | 24 GB and 12 GB VRAM | 960 and 360 GB/s | 35B class and up | n/a, reference scale |

Model sizes and quant files: ../models/README.md.
