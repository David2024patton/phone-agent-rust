---
name: android-crash
description: App crashed or ANR. Pull logcat, find the stack, fix.
category: android
---

# Android crash

Get the stack, then fix the cause. Do not guess the Activity.

## When to use
- Crash, ANR, "it died", red screen, process died
- The user pasted a stack or said it failed after install

## When not to use
- Build failed before install (android-build)
- Compose preview looks wrong (android-compose)

## Procedure
1. Check the run's privilege level on the app's Hands surface. Device-wide logcat needs a privileged level; at the app level, work from the stack the user pasted or the app's own logs, and say once if that is the limit.
2. Read the log with `Bash`: `logcat -d` filtered to errors and the package (or the AndroidRuntime tag). Check: a stack or FATAL EXCEPTION.
3. Search the top frames in the workspace with `Bash` (grep) or `Glob` plus `Read`. `Read` the file. Check: the crashing line.
4. Fix with `Edit`. Check: the NPE / race / bad cast is actually gone.
5. Tell the user how to relaunch. If they can, pull logcat again.

## Pitfalls
- Toybox may not have logcat flags you expect. Use `logcat -d`.
- `/data/local/tmp` is not evidence of a privileged level. The Hands surface's own level check is the evidence.
- Do not invent linker64 workarounds.

## Verification
The same launch path no longer throws that stack.
