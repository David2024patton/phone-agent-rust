---
name: linux-env
description: Command 126/127, missing git/python/node, or env looks broken. Probe with Bash first.
category: environment
---

# Linux environment

The app owns the environment its `Bash` tool runs in. You do not.

## When to use
- Exit 126 / 127, "not found", "permission denied" on a basic tool
- Need git, python, node, or a compiler
- You are about to poke `/data/local/tmp` to "see if the privileged level works"

## When not to use
- The command failed with a normal non-zero and stderr from the program itself

## Procedure
1. Probe once with `Bash`: `command -v git python3 node; git --version; python3 --version; node --version`. Check: you know which pieces answer and which are missing.
2. Tell the user what the probe found, in plain words: which tool is missing or which exit code came back.
3. If a basic tool is missing, say so plainly and stop. Alpha83 has no environment installer to offer here; do not retry linker64 or toybox hacks, and do not invent PATH entries.
4. If the job needs a privileged level (for example a system command), say so and name the level the Hands surface reports. Do not loop `pm` or system paths at the app level.
5. After the user changes something, run the same probe once more, then continue the original task.

## Pitfalls
- Never invoke `/system/bin/linker64` yourself.
- `/data/local/tmp` is not a status API. The Hands surface's level check is the status for privilege.

## Verification
The next real command runs in the environment the probe described, or the user was told plainly what is missing.
