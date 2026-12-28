# GitHub connector: the case (Phase 11)

Status: steps 1 to 3 of Phase 11 (contract, device flow
sign-in, read tools) landed with app version 0.16.0. Step 4,
the write tools behind approvals, is built and fixture
tested in the crate `core/19-connector-github` (package
`pa-connector-github`). Wiring the write tools into the app
(the registry builder passing the setting in, the shell
transport learning the write verbs, the agent loop calling
`note_approval` when the user allows a parked call) is the
integration step, owned by the coordinator.

## What it connects

GitHub. Sign-in is the OAuth device flow (or a personal
token handed in by the caller), and the token is held by
the caller's storage and passed in per call. The token
appears in no log, pulse, file, or test fixture with a
real shape; the tests use a made-up example token in the
shape GitHub documents.

The crate does no network work itself: it presents the
shared connector contract (identity, `AuthState`, a
plain-words `HealthReport`), an `Http` trait seam the app
shell implements, and tools that answer in compact plain
text. Write calls go through three verbs on that seam
(`post_json`, `put_json`, `delete_json`); a transport
that does not implement them answers that it cannot send
write calls yet, in plain words, so a write attempted
through a read-only transport fails honestly.

## The read tools

Eight tools, family `github_read`, all reads, on by
default once connected: `github_list_repos`,
`github_list_files`, `github_read_file`,
`github_list_issues`, `github_read_issue`,
`github_list_pull_requests`, `github_read_pull_request`,
`github_workflow_runs`.

## The write tools

Four tools, family `github`, offered only when the
`github_write_tools_enabled` setting is on. When the
setting is off, the write tools are absent from the tool
schemas entirely, and a call to one returns the honest
not-enabled text and runs nothing.

| Tool | Class | What it does |
| --- | --- | --- |
| `github_prepare_pull_request` | DraftIntent | Reads the current files through the read path, works out a diff summary, and stores the change set under a prepare id. Makes no network write of any kind. |
| `github_push_prepared` | WorldActing, approval stage one | Pushes a stored change set: creates the branch when absent, then one commit per file through the Contents API. |
| `github_open_pull_request` | WorldActing, approval stage two | Opens the pull request for a pushed change set. |
| `github_comment_issue` | WorldActing, single approval stage (stage zero) | Posts one comment on one issue. |

### The two stages, in order

A pull request goes out in two approved steps, and the
order cannot be swapped:

1. Prepare (no approval needed, nothing sent). The
   prepare result carries the diff summary and a
   plain-words summary of what a push would do.
2. Push (stage one approval). David approves the prepared
   change; only then does the branch and its commits
   reach GitHub.
3. Open (stage two approval). David approves opening the
   pull request; only then does the pull request exist.

An open attempted before its push refuses, saying the
change has not been pushed yet. A rejected or unapproved
step sends nothing.

### Draft-don't-send

The agent prepares, David approves, then it posts, and a
pull request opens as a draft unless the stage two
approval payload the user approved says otherwise (the
approved call's `draft` argument set to false). The
default in the schema is draft true.

### The grant rule

No write reaches GitHub without its approval record.
When the user allows a parked call, the agent loop hands
the approval record to the connector through
`note_approval`. An Allow record becomes a grant keyed
by its payload hash (the fingerprint of the tool name
and the exact arguments, from pa-approvals). An executor
runs only when a grant matches its own fingerprint and
its approval stage, and running consumes the grant, so
one approval buys exactly one execution. A Deny record
is never a grant. An executor called without a matching
grant returns a refusal whose text says the write has no
approval record and did not run, and it makes no HTTP
call at all.

The binding is the prepare id and the stored change set,
never the summary text. The `summary` argument on the
push and open tools is the model's copy of the prepare
result, carried so the approval prompt can read it back
verbatim to the user. The stored change set cannot be
edited after prepare time (only its state moves forward:
prepared, pushed, opened), so what was approved is what
runs.

## Honest limits

- A prepared change does not survive the app closing.
  The prepared store is in memory for the life of one
  registry instance (one run). Close the app and the
  prepare is gone; the fix is to prepare again, which
  re-reads the files and re-states the diff.
- A push is one commit per file through the Contents
  API, not a single commit for the whole change set.
  That is the price of pushing without a local clone.
- If a push fails part way, it stops at the file that
  failed and says which files were already committed on
  the branch. The prepared change stays marked not
  pushed, so it can be pushed again after the problem is
  fixed; files already committed are simply written
  again with the same content.
- A file the read path truncates (the read tools keep
  the first 8000 characters of a file) is named in the
  prepare result as not diffable: no line counts are
  given for it, the prepare still succeeds, and pushing
  replaces the whole file.
- Deleting a file that is already gone needs no commit
  and is reported as a note, not an error.

## Context cost

The read family is charged as before. The write family
adds four tool schemas when enabled, at roughly the same
per-tool size as the read tools, and they load only when
the setting is on and the job needs the family.
