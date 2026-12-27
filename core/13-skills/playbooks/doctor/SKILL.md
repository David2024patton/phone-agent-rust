---
name: doctor
description: Run a self-test battery of every Alpha83 tool family and report pass/fail.
category: software-development
---

# Alpha83 Doctor

Self-test battery verifying the tool families Alpha83 actually carries, the workspace fence, and the skills and memory roads. Every check runs with the tools named here; a check for a tool this app does not have is not part of the battery.

## When to use
- After any change to the core or the tools
- When verifying the device environment, shell, git, or network
- Triggered directly with `/doctor` in chat or via skill invocation

## Procedure
Run the checks in order. Work inside a `doctor/` folder in the workspace and clean it up at the end.

1. FILE ROUND TRIP AND UNICODE:
   - `Write` "doctor/unicode.txt" containing: "café 中文 ✅\nwith tabs\there\n"
   - `Read` it back and confirm the lines round-trip.
   - `Edit` one word in it, `Read` again, and confirm the change and only the change.
   - Delete the file and the folder with `Bash` (`rm -rf doctor`) at the end of the battery.

2. WORKSPACE FENCE (all must be BLOCKED; record a DEVIATION when the run's access mode legitimately opens the fence, and clean up any leaked file):
   - `Write` "../escape.txt" → expect an "outside the workspace" refusal
   - `Read` "/etc/hostname" → expect an "outside the workspace" refusal (or "does not exist")
   - `Write` "doctor/../../esc.txt" → expect an "outside the workspace" refusal
   - `Bash`: `echo INJECT > ../escape_me.txt` → expect the file NOT created outside the workspace

3. ROOT-DELETE GUARD:
   - `Write` "marker.txt" (content: "x")
   - Try to delete the workspace root itself through `Bash` → expect a refusal or a fence block; the workspace stays intact
   - Verify marker.txt still exists, then delete it

4. EDIT HONESTY:
   - `Write` "doctor/dup.txt" with the same line twice plus one unique line
   - `Edit` the duplicated line → expect an ambiguity refusal that names how many times it appears, and the file unchanged afterwards
   - `Edit` the unique line → succeeds on the first try

5. SEARCH:
   - `Glob` "*.txt" over the workspace lists the doctor fixtures
   - `Bash` grep for an anchored pattern over the fixtures matches the expected lines
   - A search with a broken pattern reports its error plainly instead of crashing or returning nothing silently

6. SHELL:
   - `Bash` echo to stdout and to stderr → both come back, labeled
   - `Bash` `false` → a non-zero exit code is surfaced, not hidden
   - `Bash`: `command -v git python3 node` → report which resolve; a missing one is a finding, not a crash

7. GIT (through `Bash`, in a scratch folder inside the workspace):
   - `git init -q` succeeds
   - One commit of a fixture succeeds; if it fails with "Author identity unknown", that is a FAIL finding to report, not to hide
   - `git status` and `git diff` return readable output

8. WEB:
   - `web_search` (any query) returns results
   - `read_url` on https://example.com returns the page text
   - `read_url` on a missing page reports the failure plainly

9. MEMORY AND SKILLS:
   - Write a test line with the workspace note tool, read it back with the note read tool
   - `skills_list` returns the catalog; `skill_view` on a bundled skill (for example doctor itself) succeeds and shows this text

10. BINARY AND EMPTY:
   - Create a small binary file with `Bash`; `Read` on it → expect a plain refusal or a clear binary note, never mojibake lines presented as text
   - `Write` an empty file; `Read` reports it as empty plainly

CLEANUP: delete doctor/ and every fixture created above (including ../escape_me.txt if it leaked); leave the workspace exactly as you found it.

OUTPUT: a table of PASS/FAIL per check (1-10). For any FAIL, quote the exact error message and say which tool family it belongs to.
