# internal/depth

Carries the run depth tiers (TODO T-H.26
pattern 8): how deep a run judges, and what each depth
is allowed to conclude. The tiers are the honest shape
of the workbench's run types: a cheap pass must not
speak with the authority of a full review.

- Quick: findings only. No verdict word, no
verification stage, explicitly unverified.
- Standard: verified findings, but the best verdict
is capped below approve. No baseline stamp, no
survey cache write.
- Full: everything. The only tier that can approve,
stamp a baseline, or write the survey cache.

An empty depth parses as Full: every run created
before tiers existed was a full review, and the record
keeps saying so.

## Public surface

Types: `Tier`.

Functions and methods: `CanApprove`, `CanStampBaseline`, `CanWriteSurveyCache`, `IssuesVerdict`, `Of`, `Parse`, `Verified`.

Constants and variables: `FormatVersion`, `Full`, `Quick`, `Standard`.
