---
name: git
description: Status, branch, commit, push or pull. Never force-push unless asked.
category: repo
---

# Git

Run git through `Bash` in the workspace. Push only when asked.

## When to use
- status, diff, commit, branch, pull, push, clone

## When not to use
- The workspace is not a repo and the user did not ask to init one

## Procedure
1. `git status` through `Bash`. If git is missing, say so plainly; Alpha83 has no environment installer to offer here.
2. `git diff` before you commit. Check: you know every path.
3. Stage deliberately (`git add` the paths you mean) and `git commit` with a message that says why.
4. Push, pull, and branch with `git push`, `git pull`, `git checkout -b`. Check: the remote output.
5. Pull request, only when asked: work on a feature branch, commit, push, then open the
   pull request through the workspace's connected forge surface with a title and a short
   summary. Run the build and tests first, since the description should report real checks.
   Share the link it returns.
6. Never `git push --force` or `--force-with-lease` unless the user typed that.

## Pitfalls
- Do not rewrite history to "clean up" without asking.
- Commit messages are sentences, not "update files".

## Verification
`git status` matches what you told the user (clean, or the leftover files listed).
