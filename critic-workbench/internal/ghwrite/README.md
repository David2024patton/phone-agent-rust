# internal/ghwrite

Is the Git Data API write client for run
results filing (TODO T-H.14): one commit per finished run
into the owner's results repo, built from blobs and a tree
so the commit carries exactly the run's files plus the
index update, nothing else. The client is transport only:
it holds one installation token and talks to one API base.
Which repo it may touch is the caller's assertion, made
before the client is built; the client never chooses a
target on its own, and it is only ever constructed with a
results-app token.

## Public surface

Types: `Client`, `TreeEntry`.

Functions and methods: `CommitTree`, `CreateBlob`, `CreateCommit`, `CreateRef`, `CreateTree`, `DefaultBranch`, `FileText`, `RefHead`, `UpdateRef`.
