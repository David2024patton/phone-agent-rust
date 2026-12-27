# DRIFT 0.36.110: GitHub writes, first live write (KG39)

## Disposition

Parity item KG39, "GitHub writes are fixture-proven
only; the first live write is still David's on his
phone", moves from OPEN to PHONE-PROOF in this branch.
It is not closed. The live write itself is David's end
test on his phone, and an unproven live write claimed
closed would be a false record. The ledger open count
moves 55 to 54 on this branch (a PHONE-PROOF row is
carried the same way U15, U16, and U18 are carried:
settled as far as a build lane can settle it, out of
the OPEN count, waiting on the phone proof named
below).

This is a records-only release. Reading the row, the
0.19.0 record, and the code at this branch's base
(c81938e, 0.36.54) shows everything that can be built
and proven without a live write is already built and
fixture-proven. No code was invented for this release.

## What already stood, with evidence

The write path shipped in 0.19.0 (DRIFT-0.19.0 Part
Two) and stands unchanged in shape at this base:

- Four tools in core/19-connector-github
  (prepared.rs, write_tools.rs):
  github_prepare_pull_request (DraftIntent, reads the
  current files through the read path, stores the
  change set locally under a prepare id, returns a
  per-file diff summary, makes zero write calls),
  github_push_prepared (WorldActing, approval stage
  one), github_open_pull_request (WorldActing,
  approval stage two, opens as a draft unless the
  approved call says otherwise), and
  github_comment_issue (WorldActing, approval stage
  zero).
- Off by default: the family rides the named setting
  github_write_tools_enabled (default false, asserted
  in core/01-config tests). With the setting off the
  write tools are absent from the tool schemas, and a
  call returns the honest not-enabled text and runs
  nothing. The surface is the "GitHub write tools"
  toggle on the Approvals screen (ApprovalsActivity),
  with the line "Off until you turn it on. Even when
  on, every write still needs its approvals." The
  Approvals screen is reached from Settings, Device
  and privacy, "Approvals and blocked apps".
- The two-stage grant: an executor runs only when an
  approval record matches its tool, its stage, and
  its payload fingerprint; the grant is minted only
  by the session decision path after a user allow,
  and running consumes it, so one approval buys
  exactly one execution. A call with no matching
  grant is refused with proof "refused" and makes
  zero HTTP calls. A deny record is never a grant.
- The approvals ladder and the BLOCKED floor stand in
  front of the path: every write call is classified
  and decided by the session policy pass
  (core/07-agent-loop policy, core/12-approvals)
  before the connector grant is even consulted, and
  the tool record carries its proof word and approval
  word from the executed-action ledger.

Fixture proof at this base, in
core/19-connector-github/tests/write_tools_tests.rs
(13 tests, scripted HTTP fixtures, fixture tokens
only, no live call ever made): prepare makes no
write calls and returns a diff summary; a truncated
file is named not diffable; push without a grant
refuses and makes no calls; a wrong-stage grant
refuses; a deny record is not a grant; a stage one
grant executes in order and is consumed; open before
push refuses; a stage two grant opens the pull
request as a draft by default; draft false in the
approved call is honored; comment refuses without a
grant and posts with one; the write tools are absent
from definitions when disabled; an HTTP failure mid
push stops and reports the file; tool info reports
the write tool classes. The full workspace gate for
this branch is recorded in the landing note and the
pull request receipts.

Comparison against the original: the study clone
(source/androidharness) has no phone-side GitHub
write flow to port; its FEATURES.md mentions GitHub
only for a CLI doctor token check. KG39 was never a
missing port. It is an ours-side proof remainder: the
machinery is ours, it is proven against fixtures, and
the one thing no lane can supply is a real write
under David's own GitHub account from his phone. The
MAPPING-LEDGER row for "Open a pull request" already
says exactly this.

## Honest limits that stand

- A prepared change does not survive the app
  closing. The prepared store lives in memory for
  one run, so the end test below is one sitting:
  prepare, push, and open in the same run.
- A push is one commit per file through the Contents
  API, not one commit for the whole change set.
- If a push fails part way it stops at the failed
  file, names the files already committed on the
  branch, and the change stays marked not pushed.

## The PHONE-PROOF end test (David, on his phone)

Do this once, in one sitting, signed in as yourself.
A throwaway repository you own is the right target;
the change itself can be one harmless line.

1. Update Alpha83 to the shipped build that carries
   this release's landing, open the app, and confirm
   you are signed in to GitHub: tap the GitHub button
   in the chat header (it opens the list titled
   "Sign in"), tap the GitHub row, and finish the
   device flow sign-in if the row does not already
   show you connected. Expected: the GitHub row shows
   your account connected.
2. Turn the write tools on: Settings, Device and
   privacy, "Approvals and blocked apps", then the
   "GitHub write tools" toggle on. Its line reads
   "Off until you turn it on. Even when on, every
   write still needs its approvals." Leave the
   permission rung at "Confirm risky actions" (the
   shipped default). Expected: the toggle stays on
   when you leave and return to the screen.
3. Start a Code run and ask for a small real change
   in your throwaway repository, in words like: "In
   my repo <owner/name>, add one line to the README
   on a new branch and open a draft pull request."
   Expected first step: the assistant prepares the
   change and shows the prepare result with the diff
   summary (lines added and removed per file) and the
   tool card proof word "drafted". Nothing has been
   sent: check the repository on GitHub and confirm
   no new branch exists yet.
4. Let the run continue to the push. Expected: an
   approval prompt parks the run and reads back what
   will be pushed (the prepared change summary).
   Tap "Allow once". Expected: the push runs, the
   tool card shows the push executed, and on GitHub
   the new branch now exists with one commit per
   changed file.
5. Let the run continue to opening the pull request.
   Expected: a second, separate approval prompt
   parks the run for the open step. Tap "Allow
   once". Expected: the pull request opens as a
   draft, and the run reports its result with the
   pull request identified.
6. Confirm on GitHub itself (browser or the GitHub
   app): the draft pull request is there, under your
   account, on the branch from step 4, carrying
   exactly the change from the step 3 diff summary,
   and nothing else changed in the repository.
7. Optional second leg, same sitting: ask the
   assistant to post one comment on an issue in the
   same repository. Expected: one approval prompt,
   one "Allow once", and the comment appears on the
   issue on GitHub.

What closes the row: steps 1 to 6 completed on
David's phone, with both approval prompts seen and
allowed by David, and the draft pull request visible
on GitHub as the app's first live write. Record the
pull request link against this row and KG39 moves to
CLOSED with that link as its evidence. If any step
behaves differently from what is written here, the
row stays PHONE-PROOF and the difference is the bug
report: note the step number and what the screen
showed instead.

## What this release changed

Records only: this DRIFT file, the CHANGELOG entry,
the PARITY-LEDGER disposition of KG39 (OPEN to
PHONE-PROOF, open count 55 to 54, campaign totals
KNOWN GAP 52 to 51 and PHONE-PROOF 3 to 4 of the
same 225 compared items), and the version bump to
0.36.110 (versionCode 153 placeholder; the final
code is assigned at landing). No code, no settings,
no surface changed.
