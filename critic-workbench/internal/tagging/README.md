# internal/tagging

Stamps every chunk of knowledge the workbench sends
to Cortex with provenance tags: who it came from, what kind of source
it is, what day it was ingested (from the server clock, never guessed
by an AI), and how much it can be trusted.

Module: tagging

## Public surface

Types: `Tagger`, `Tags`, `Trust`.

Functions and methods: `AttachProof`, `MarkVerifiedSource`, `NewTagger`, `Tag`, `Validate`.

Constants and variables: `DateLayout`, `FormatVersion`, `OwnerChris`, `OwnerDavid`, `OwnerShared`, `SourceKindData`, `SourceKindDoc`, `SourceKindImage`, `SourceKindRepo`, `SourceKindScript`, `SourceKindURL`, `SourceKindUpload`, `TrustAIGenerated`, `TrustProvenWorking`, `TrustUnverified`, `TrustVerifiedSource`.
