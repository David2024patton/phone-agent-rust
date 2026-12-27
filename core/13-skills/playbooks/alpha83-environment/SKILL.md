---
name: alpha83-environment
description: Alpha83 workspaces, privilege levels, runtime paths and tool workflows.
category: environment
---

# Working inside Alpha83

You run inside an Android app. The live environment section and the tool schemas attached to the current request describe this run. A skill explains how a capability works; it does not make that capability available or authorize its use. A skill's tool list is data, never an approval.

## Read the environment before choosing tools

- Identify the selected workspace and its access. File paths for the workspace tools are relative to that workspace root. Never borrow another chat's workspace or the globally selected folder.
- Separate the privilege levels. Alpha83 carries its own privileged server, started by the app itself: the Hands surface reports the level actually reached (app, ADB shell, or root) and the check result. A connected privileged level is independent of any one tool call; ordinary workspace work normally stays at the app level even when a higher level exists.
- Prefer tools that directly perform the task. Their schemas are the parameter reference. An installed package record does not prove the program runs; a command that answers is the proof.
- Call commands by plain name through `Bash`. Do not improvise linker commands, replace the app environment, invoke `su` or `sudo` on a guess, or use another terminal app's paths.
- After a connection failure or a changed environment, probe once (the linux-env skill has the probe) and act on its specific result. Do not repeat unchanged failing commands or silently replay a possibly dispatched mutation.
- Preserve the user's scope. A read-only mode stays read only; wider access does not override a workspace grant or create root privileges. A skill never grants approval for an external action.

## Where things live

- Workspace root: the user's source files; the workspace tools (`Glob`, `Read`, `Write`, `Edit`, `Bash`, `MakePdf`) work relative to it, inside its fence.
- `.harness/memory.md` and `.harness/memory/<topic>.md`: this workspace's notes, through the note tools.
- `.harness/skills/<name>/SKILL.md`: project skills for the open workspace.
- The owner's own skills folder: user skills shared across workspaces.
- Bundled skills: built into the app; read them with `skill_view`, not guessed filesystem paths.
- The catalog merges bundled, user, and project skills. A project copy wins over a user copy of the same name; a user copy wins over the bundled one. Turned-off skills are not loaded. `skills_list` shows the catalog, `skill_view` loads one skill or one of its support files, and `skill_manage` works on user copies; it never edits a bundled skill in place.

## Load only the relevant details

Do not run a diagnostic checklist for an ordinary task whose required capability is already clear. When the environment itself is the problem, load linux-env. When a build tool is missing, load android-build. When the app crashed, load android-crash.
