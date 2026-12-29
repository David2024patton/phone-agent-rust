# internal/ghreview

Is the GitHub pull request review client
for the Critic Workbench (TODO T-H.22, wave 5a): a finished
diff run posts ONE review on the pull request it judged, a
walkthrough summary plus inline comments anchored to diff
lines, and re-pushes update the standing summary comment
instead of piling up new ones.

The client is transport only, built like internal/ghwrite:
it holds no credential of its own. Every call resolves its
token through the injected TokenSource, which in production
is the READ GitHub App's installation minter (the app that
already reads the code; once it holds Pull requests write,
the same installation token posts reviews). The results
app's minter is never referenced here: the T-H.14 wall
stands, a token that writes results never reviews code and
a token that reviews code never files results.

The workbench advises, it does not gate: the only review
event this package can send is COMMENT. APPROVE and
REQUEST_CHANGES are refused at the client boundary, never
sent, so no caller can turn a critic verdict into a merge
block by accident.

## Public surface

Types: `APIError`, `AnchorCandidate`, `Client`, `DiffHunks`, `ReviewComment`, `ReviewRequest`, `TokenSource`.

Functions and methods: `AddedLines`, `Error`, `Files`, `FilterAnchored`, `Has`, `IsAPIError`, `Marker`, `NewClient`, `ParseDiff`, `PostReview`, `UpdateSummary`, `WithMarker`.

Constants and variables: `DefaultBaseURL`, `EventComment`.
