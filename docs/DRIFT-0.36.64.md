# DRIFT 0.36.64: Projects and thread folders (KG2)

## What shipped

Parity item KG2, "Projects and thread folders: the Projects
tab renders No projects yet. with no create path", is CLOSED
in this branch. The ledger count moves 55 to 54 on this
branch, recomputed from the ledger rows.

The original shape, read from ui/projects/ProjectsScreen.kt
and workspace/ChatWorkspaces.kt: projects are named groups,
sessions (threads) carry a projectId, the Projects screen
lists each project with its chat count, offers a create
path, and opens a project to its chats. Folders group
threads inside a project.

Ours:

- New module core/30-projects (pa-projects), one job per
  file: model.rs (Project and Folder records, name
  normalization, id validation), store.rs (one
  projects.json file under the projects root, atomic
  tmp-then-rename writes, project and folder create,
  rename, and delete with named caps enforced). Event
  name constants only; diagnostics carry event names and
  counts, never names or content.
- Thread assignment rides on the thread record itself:
  projectId and folderId fields in the Rust thread
  summaries (app-core threads.rs), in ChatStore
  ThreadData, in save and load, and a ChatStore.setProject
  helper in the setArchived shape. Deleting a project
  clears its threads assignments first; threads are
  never deleted by a project delete.
- Shell: ProjectStore.java parses the native list and
  wraps create, rename, and delete for projects and
  folders. ProjectsUi.java renders the Projects tab:
  a New project button and name dialog, the real project
  list with folders, per-project and per-folder Add chat
  pickers that assign a thread, thread rows that open
  the thread, a Delete project action, and an Unassigned
  chats section so no thread is ever hidden. The old
  bare "No projects yet." stub now shows only when the
  store is truly empty, beside the create button.
- Settings (core/01-config, all named): projects_enabled
  (default on), projects_name_max_chars (80),
  projects_folder_name_max_chars (80),
  projects_max_projects (200),
  projects_max_folders_per_project (50),
  projects_create_label, projects_create_folder_label,
  projects_empty_label.

## Honest gaps

- PHONE-PROOF: emulator proof was held for the
  ubuntu-server 02:00 EST reboot window and the AVD
  harness64 re-verification that follows it. End test on
  a phone or the re-verified emulator: open Code mode,
  Projects tab, create a project, create a folder in it,
  add an existing chat to the folder, reopen the app and
  confirm the project, folder, and assignment persist,
  then delete the project and confirm the chat survives
  unassigned.
- Project rename is wired in the core and JNI but has
  no button on the Projects tab in this release; folder
  rename and delete likewise ride the core without a
  tab button yet. Create, assign, open, and project
  delete are the tab paths.
- The original also carries per-project workspaces and
  a project overview screen; this release matches the
  ledger row (projects, thread folders, create path,
  assignment, real listing), not the full workspace
  surface, which stays with its own ledger items.

## Gates

Recorded in the landing note at
scratch/0.36.64-landing-state.md.
