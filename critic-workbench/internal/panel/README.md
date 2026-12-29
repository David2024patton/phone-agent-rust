# internal/panel

Implements the Critic Workbench panel.

Design law, settled by David on 2026-10-29: the panel is five
identical full-spectrum critics. They are not split by role. Every
critic runs every lens. Critics differ only in the order they walk
the lenses and in their framing, which decorrelates their passes
without giving any critic a blind spot another critic owns.

The five report headings (Architecture, Security, Code Quality,
Business Logic, Performance) are a presentation grouping only.
They never decide which critic looks at what.

## Public surface

Types: `Band`, `BoundaryRefusal`, `BoundaryRemap`, `ChecklistBoundary`, `CoverageError`, `CoverageGap`, `CoverageReceipt`, `CoverageReduction`, `CoverageSet`, `Critic`, `CriticProgress`, `CriticResult`, `DropReason`, `DroppedFinding`, `Finding`, `Group`, `Options`, `Pass`, `PassPlan`, `Profile`, `Runner`, `RunnerFactory`, `Section`.

Functions and methods: `Admits`, `BandFor`, `BuildPanel`, `Check`, `CheckEvidence`, `CompactRulebookSection`, `CompactSystemPrompt`, `CompactSystemPromptForLanguages`, `Complete`, `ConsensusSort`, `DisplayEvidence`, `Error`, `EvidenceGate`, `Filter`, `FrameMaterial`, `Gaps`, `GateFindings`, `GroupByHeading`, `Header`, `Lenses`, `MaterialFor`, `Narrow`, `NarrowDetailed`, `NewChecklistBoundary`, `NewCoverageSet`, `NormalizeCategory`, `NormalizeEvidence`, `NormalizeSeverity`, `NormalizeTitle`, `PassNamed`, `PlanPasses`, `PrefixFingerprint`, `ProfileFor`, `ProfileLine`, `Receipts`, `Record`, `RecordSeating`, `Reductions`, `RestrictCritic`, `RulebookSection`, `RunPanel`, `RunPanelChunked`, `RunPass`, `SplitSections`, `SplitSectionsByFile`, `SystemPrompt`, `WithMaterial`.

Constants and variables: `AllLenses`, `BandLoneWolf`, `BandMajority`, `BandUnanimous`, `CoverageFormatVersion`, `DefaultMaxSectionChars`, `DropReasonBadConfidence`, `DropReasonChecklistIDNotAllowed`, `DropReasonChecklistLensMismatch`, `DropReasonEvidenceNotInSource`, `DropReasonNoEvidence`, `DropReasonNoScenario`, `DropReasonNone`, `DropReasonOutsideProfile`, `DropReasonUnknownCategory`, `DropReasonUnknownChecklistID`, `HeadingArchitecture`, `HeadingBusinessLogic`, `HeadingCodeQuality`, `HeadingPerformance`, `HeadingSecurity`, `PanelSize`, `ProfileDocument`, `ProfileGate`, `ProfilePair`, `ProfileRepo`, `ProfileSite`.

## Neighbors

Imports: `internal/diag`, `internal/rulebook`.
