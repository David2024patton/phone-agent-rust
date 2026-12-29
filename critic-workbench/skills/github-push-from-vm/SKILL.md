# GitHub Push From This VM

## Purpose
Get a local repo onto David's GitHub (his personal account David2024patton or the AlphaFlux-llc org) and run git pushes and pulls from this VM, using the access paths that actually work here. Learned the hard way on 2026-12-07 while publishing the Critic Workbench repo.

## The two doors (do not confuse them)
1. **API door, api.github.com.** The stored GitHub PAT, reached through the legacy connector's surrogate helpers. Works for repo reads, PRs, merges, workflow runs, forks, and Contents API write/delete. The surrogate only resolves on api.github.com egress; it is not a general git credential.
2. **Git door, github.com over SSH.** This VM's own key, `~/.ssh/id_ed25519`, added to David2024patton's GitHub account on 2026-12-07 with the title "Muse VM" (fingerprint SHA256:vcdI3sknmRz17+faa7i4FtuY9TfHRPRNrhaezVLQbCQ), read/write. This is the only working path for git push/pull/clone of real repos.

## Hard rules
- **Git over HTTPS with the PAT does not work.** Bearer header, credential helper, and token-as-username were all tried on 2026-12-07; every one fails with "Password authentication is not supported for Git operations." Do not retry them.
- **The shell runs as root**, so plain ssh and git look for keys in /root/.ssh and fail with "Permission denied (publickey)". Run every git network command with the key named explicitly:
  `GIT_SSH_COMMAND="ssh -i /home/hatch/.ssh/id_ed25519 -o IdentitiesOnly=yes" git push origin main`
- **Never bake the SSH command into .git/config** (core.sshCommand and friends). The runtime git guard treats custom config entries as untrusted, moves the config aside, and drops them. Env var per command only.
- The GitHub MCP connector cannot see the AlphaFlux-llc org repos (reads 404). Use the legacy CLI or raw API scripts for org work.

## Creating a repo in the org
The stored PAT is NOT org-admin, so it cannot create repos under AlphaFlux-llc. Create org repos through the browser signed in as David2024patton (org owner): https://github.com/organizations/AlphaFlux-llc/repositories/new. For a repo that will receive a push of existing history, create it completely EMPTY: no README, no .gitignore, no license.

Sensitive account changes (adding an SSH key is the proven case) trigger GitHub sudo mode: a GitHub Mobile approval showing two digits. Those requests EXPIRE fast; the first one on 2026-12-07 timed out before the resumed browser task got back. When David approves, resume the browser task immediately.

## Before a first publication of any repo
Run a secret scan over the tree AND the history before anything goes up:
`git grep -nIE 'sk_live_[A-Za-z0-9]|ghp_[A-Za-z0-9]{20}|github_pat_[A-Za-z0-9]|AKIA[0-9A-Z]{16}|xox[bap]-[A-Za-z0-9]|-----BEGIN (RSA |EC |OPENSSH )?PRIVATE KEY-----' $(git rev-list --all)`
Empty values in a .env.example and obvious fakes inside test fixtures are fine. Anything real stops the push and goes to David.

## Whole-repo publication (the proven sequence)
1. Secret scan (above), clean.
2. Create the empty repo in the org via the browser (above), private unless David says otherwise. Private still lets org members see and fork it (org forking of private repos was enabled 2026-12-07).
3. `git remote add origin git@github.com:AlphaFlux-llc/<repo>.git`
4. Push everything: `GIT_SSH_COMMAND="ssh -i /home/hatch/.ssh/id_ed25519 -o IdentitiesOnly=yes" git push --mirror origin`
5. Verify two independent ways before reporting done: `git ls-remote origin` (ref count, and the remote main sha must equal the local main sha) and an API read-back of the repo (visibility, default branch, branch count).

## API work reminders
- Legacy CLI: `~/workspace/custom-connectors/custom.legacy-github/bin/github.py`, needs `PYTHONPATH=/opt/muse/skills/custom-connector-setup/bin` (the dynamic_credentials module lives there).
- Raw API scripts: import dynamic_credentials from that same path, call `add_surrogate_to_request(req, "custom.github", allowed_hosts=["api.github.com"])`, read bodies with `read_json_response`.
- Org facts: AlphaFlux-llc; David2024patton is owner; christcr2012 is a member with read access.
