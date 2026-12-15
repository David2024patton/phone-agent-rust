# PlayStation 5

A strong inference box with a hard condition: it only opens up when
jailbroken. Checked 2026-12-15 against the PS5LM project.

- Hardware: 16 GB GDDR6 unified memory, pipe 448 GB/s, RDNA 2
  graphics
- Usable for model plus context through PS5LM: about 11.4 GB

## What it pushes (PS5LM, measured on a PS5 Slim)

- Qwen3.5-0.8B: 207 tok/s
- Qwen3.5-9B: 55 tok/s
- Qwen3.8-27B at 2 bits: about 20 tok/s
- Serves an OpenAI-style and Anthropic-style API on the local network
  (port 8081); the console is the server, other devices are clients.

Project: https://github.com/cobanov/PS5LM

## The conditions

- PS5 on firmware 7.00 to 13.60, already jailbroken, with homebrew
  payloads (kstuff-lite, etaHEN, ShadowMountPlus).
- Updating firmware or returning to Sony's network can end the
  setup. A jailbroken console is a fixed lab machine, not a daily
  driver.
- One research project streams a 125B mixture-of-experts model's
  experts from the SSD on a Linux-booted PS5 at about 3 tok/s. A
  stunt that proves the pipe, not a practical tool.
