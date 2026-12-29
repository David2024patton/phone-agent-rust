# claims checklist

Lens: claims  
Checklist version: 1.3.0  
Items: 35

Verbatim rendering of the bundled JSON beside this file. The JSON is the source of truth.

## CLAIMS-TFC-001: Find the original source, not the aggregator.

- Level: 1
- Severity if failed: critical
- Rubric ref: rubric:claims:tfc
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Find the original source, not the aggregator. Trace the number up the citation chain until you hit whoever generated it. If three outlets cite one study, that is one source, not three (circular reporting).

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Find the original source, not the aggregator. Trace the number up the citation chain until you hit whoever generated it. If three outlets cite one study, that is one source, not three (circular reporting).

How to test:

Inspect the artifact against: Find the original source, not the aggregator. Trace the number up the citation chain until you hit whoever generated it. If three outlets cite one study, that is one source, not three (circular reporting).

## CLAIMS-TFC-002: Check the source actually says what the work claims. Misquotation is the most common subtle defect. Quote the source's own words back.

- Level: 1
- Severity if failed: critical
- Rubric ref: rubric:claims:tfc
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Check the source actually says what the work claims. Misquotation is the most common subtle defect. Quote the source's own words back.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Check the source actually says what the work claims. Misquotation is the most common subtle defect. Quote the source's own words back.

How to test:

Inspect the artifact against: Check the source actually says what the work claims. Misquotation is the most common subtle defect. Quote the source's own words back.

## CLAIMS-TFC-003: Assess the source. Primary (the body that generated the data) vs secondary (someone reporting

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:tfc
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Assess the source. Primary (the body that generated the data) vs secondary (someone reporting it). Peer-reviewed vs blog vs vendor whitepaper vs press release.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Assess the source. Primary (the body that generated the data) vs secondary (someone reporting it). Peer-reviewed vs blog vs vendor whitepaper vs press release.

How to test:

Inspect the artifact against: Assess the source. Primary (the body that generated the data) vs secondary (someone reporting it). Peer-reviewed vs blog vs vendor whitepaper vs press release.

## CLAIMS-TFC-004: Date it. Numbers move. Anything past its shelf life is OUTDATED, not TRUE.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:tfc
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Date it. Numbers move. Anything past its shelf life is OUTDATED, not TRUE.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Date it. Numbers move. Anything past its shelf life is OUTDATED, not TRUE.

How to test:

Inspect the artifact against: Date it. Numbers move. Anything past its shelf life is OUTDATED, not TRUE.

## CLAIMS-SSW-001: Sample size and power. A 3 percent lift on 40 users is noise. Ask for n and the confidence interval.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:ssw
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Sample size and power. A 3 percent lift on 40 users is noise. Ask for n and the confidence interval.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Sample size and power. A 3 percent lift on 40 users is noise. Ask for n and the confidence interval.

How to test:

Inspect the artifact against: Sample size and power. A 3 percent lift on 40 users is noise. Ask for n and the confidence interval.

## CLAIMS-SSW-002: p-hacking and multiple comparisons. If 20 metrics were tested and one is significant, that is the expected false positive, not a finding.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:ssw
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: p-hacking and multiple comparisons. If 20 metrics were tested and one is significant, that is the expected false positive, not a finding.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: p-hacking and multiple comparisons. If 20 metrics were tested and one is significant, that is the expected false positive, not a finding.

How to test:

Inspect the artifact against: p-hacking and multiple comparisons. If 20 metrics were tested and one is significant, that is the expected false positive, not a finding.

## CLAIMS-SSW-003: Selection and survivorship. Who is missing from the dataset. Did failures get dropped.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:ssw
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Selection and survivorship. Who is missing from the dataset. Did failures get dropped.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Selection and survivorship. Who is missing from the dataset. Did failures get dropped.

How to test:

Inspect the artifact against: Selection and survivorship. Who is missing from the dataset. Did failures get dropped.

## CLAIMS-SSW-004: Correlation dressed as causation. "Users who X churn less" is not "doing X stops churn". Demand the mechanism or the experiment.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:ssw
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Correlation dressed as causation. "Users who X churn less" is not "doing X stops churn". Demand the mechanism or the experiment.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Correlation dressed as causation. "Users who X churn less" is not "doing X stops churn". Demand the mechanism or the experiment.

How to test:

Inspect the artifact against: Correlation dressed as causation. "Users who X churn less" is not "doing X stops churn". Demand the mechanism or the experiment.

## CLAIMS-SSW-005: Base rate neglect. A conversion rate without the denominator is meaningless.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:ssw
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Base rate neglect. A conversion rate without the denominator is meaningless.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Base rate neglect. A conversion rate without the denominator is meaningless.

How to test:

Inspect the artifact against: Base rate neglect. A conversion rate without the denominator is meaningless.

## CLAIMS-SSW-006: Overfitting. A model or rule tuned and evaluated on the same data proves nothing. Demand a holdout.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:ssw
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Overfitting. A model or rule tuned and evaluated on the same data proves nothing. Demand a holdout.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Overfitting. A model or rule tuned and evaluated on the same data proves nothing. Demand a holdout.

How to test:

Inspect the artifact against: Overfitting. A model or rule tuned and evaluated on the same data proves nothing. Demand a holdout.

## CLAIMS-SSW-007: Recomputed math. Recalculate every total, percentage, and conversion from the stated inputs. Arithmetic errors hide in confident documents.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:ssw
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Recomputed math. Recalculate every total, percentage, and conversion from the stated inputs. Arithmetic errors hide in confident documents.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Recomputed math. Recalculate every total, percentage, and conversion from the stated inputs. Arithmetic errors hide in confident documents.

How to test:

Inspect the artifact against: Recomputed math. Recalculate every total, percentage, and conversion from the stated inputs. Arithmetic errors hide in confident documents.

## CLAIMS-WTL-001: Provenance on every number: source URL, observation date, method tag (live fetch, crawl, doc, secondary, estimate).

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:wtl
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Provenance on every number: source URL, observation date, method tag (live fetch, crawl, doc, secondary, estimate).

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Provenance on every number: source URL, observation date, method tag (live fetch, crawl, doc, secondary, estimate).

How to test:

Inspect the artifact against: Provenance on every number: source URL, observation date, method tag (live fetch, crawl, doc, secondary, estimate).

## CLAIMS-WTL-002: The gap analysis. What did the work leave out: the failing competitor, the hidden cost, the untested assumption.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:wtl
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: The gap analysis. What did the work leave out: the failing competitor, the hidden cost, the untested assumption.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: The gap analysis. What did the work leave out: the failing competitor, the hidden cost, the untested assumption.

How to test:

Inspect the artifact against: The gap analysis. What did the work leave out: the failing competitor, the hidden cost, the untested assumption.

## CLAIMS-WTL-003: The parity reality check. For competitor claims, does the cited source actually show what is claimed, verbatim.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:wtl
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: The parity reality check. For competitor claims, does the cited source actually show what is claimed, verbatim.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: The parity reality check. For competitor claims, does the cited source actually show what is claimed, verbatim.

How to test:

Inspect the artifact against: The parity reality check. For competitor claims, does the cited source actually show what is claimed, verbatim.

## CLAIMS-OAA-001: Circular-source map. Where multiple citations collapse to one origin.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:oaa
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Circular-source map. Where multiple citations collapse to one origin.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Circular-source map. Where multiple citations collapse to one origin.

How to test:

Inspect the artifact against: Circular-source map. Where multiple citations collapse to one origin.

## CLAIMS-OAA-002: Recomputed figures. The work's math vs your recomputation, side by side.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:oaa
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Recomputed figures. The work's math vs your recomputation, side by side.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Recomputed figures. The work's math vs your recomputation, side by side.

How to test:

Inspect the artifact against: Recomputed figures. The work's math vs your recomputation, side by side.

## CLAIMS-OAA-003: Gap list. Missing competitors, costs, and failure modes.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:oaa
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Gap list. Missing competitors, costs, and failure modes.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Gap list. Missing competitors, costs, and failure modes.

How to test:

Inspect the artifact against: Gap list. Missing competitors, costs, and failure modes.

## CLAIMS-FMT-001: Aggregator cited as primary. Vendor benchmark dressed as independent measurement.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:fmt
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Aggregator cited as primary. Vendor benchmark dressed as independent measurement.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Aggregator cited as primary. Vendor benchmark dressed as independent measurement.

How to test:

Inspect the artifact against: Aggregator cited as primary. Vendor benchmark dressed as independent measurement.

## CLAIMS-FMT-002: Circular reporting mistaken for corroboration.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:fmt
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Circular reporting mistaken for corroboration.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Circular reporting mistaken for corroboration.

How to test:

Inspect the artifact against: Circular reporting mistaken for corroboration.

## CLAIMS-FMT-003: Stale figure presented as current. Rounded number presented as measured.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:fmt
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Stale figure presented as current. Rounded number presented as measured.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Stale figure presented as current. Rounded number presented as measured.

How to test:

Inspect the artifact against: Stale figure presented as current. Rounded number presented as measured.

## CLAIMS-FMT-004: Significance claimed from an underpowered or cherry-picked sample.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:fmt
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Significance claimed from an underpowered or cherry-picked sample.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Significance claimed from an underpowered or cherry-picked sample.

How to test:

Inspect the artifact against: Significance claimed from an underpowered or cherry-picked sample.

## CLAIMS-R-001: `references/fallacies.md`: the shared 18-fallacy catalogue (from yegor256/critic). Quote the trigger line, name the fallacy, give the one-line remedy.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:r
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: `references/fallacies.md`: the shared 18-fallacy catalogue (from yegor256/critic). Quote the trigger line, name the fallacy, give the one-line remedy.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: `references/fallacies.md`: the shared 18-fallacy catalogue (from yegor256/critic). Quote the trigger line, name the fallacy, give the one-line remedy.

How to test:

Inspect the artifact against: `references/fallacies.md`: the shared 18-fallacy catalogue (from yegor256/critic). Quote the trigger line, name the fallacy, give the one-line remedy.

## CLAIMS-LB2-001: Bound fact: claim verification uses the search tool the run configuration supplies (the operator's metasearch instance when the run declares one

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:lb2
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Bound fact: claim verification uses the search tool the run configuration supplies (the operator's metasearch instance when the run declares one, otherwise the run's default web search). No endpoint is assumed by the method.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Bound fact: claim verification uses the search tool the run configuration supplies (the operator's metasearch instance when the run declares one, otherwise the run's default web search). No endpoint is assumed by the method.

How to test:

Inspect the artifact against: Bound fact: claim verification uses the search tool the run configuration supplies (the operator's metasearch instance when the run declares one, otherwise the run's default web search). No endpoint is assumed by the method.

## CLAIMS-LB2-002: Why the run's tool is used first: when the run declares the operator's instance, it is searched before any public search tool

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:lb2
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Why the run's tool is used first: when the run declares the operator's instance, it is searched before any public search tool, per the deep-research method, because its results are reproducible for the run record.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Why the run's tool is used first: when the run declares the operator's instance, it is searched before any public search tool, per the deep-research method, because its results are reproducible for the run record.

How to test:

Inspect the artifact against: Why the run's tool is used first: when the run declares the operator's instance, it is searched before any public search tool, per the deep-research method, because its results are reproducible for the run record.

## CLAIMS-LB2-003: Portable assumption: any metasearch or web search tool works for the verification step; the instance is a preference, not a requirement of the lens.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:lb2
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Portable assumption: any metasearch or web search tool works for the verification step; the instance is a preference, not a requirement of the lens.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Portable assumption: any metasearch or web search tool works for the verification step; the instance is a preference, not a requirement of the lens.

How to test:

Inspect the artifact against: Portable assumption: any metasearch or web search tool works for the verification step; the instance is a preference, not a requirement of the lens.

## CLAIMS-INF-001: Recompute the roofline before repeating any speed claim: claimed tokens per second times streamed bytes per token cannot exceed the card's peak bandwidth.

- Level: 1
- Severity if failed: critical
- Rubric ref: rubric:claims:inf
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": ["rust", "go"], "artifactTypes": ["inference-engine"], "predicate": "always when a tokens-per-second figure is stated for a named model on named hardware"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Every stated decode rate for Muse-Glimmer-30B on the RX 7900 XTX is at or under the recomputed ceiling: the registry's streamed_weight_bytes_per_token (15988015104 bytes, 14.89 GiB excluding the embedding lookup) divided into 960 GB/s peak bandwidth gives 60.04 tok/s for batch-1 non-speculative decode, verified by scripts/inference/gguf-audit.py against the physical file. Speculative rates are stated with their depth and acceptance alongside, never as the plain decode rate.

Fail criteria:

Any stated rate whose implied bandwidth exceeds the card's peak (a 75 tok/s claim for this file implies about 1199 GB/s on a 960 GB/s card) is repeated without the recomputation, or a speculative rate is quoted as the base rate.

How to test:

Take the claim's tok/s, multiply by the registry's streamed bytes per token from gguf-audit.py output, and compare against the named card's peak bandwidth. If the product exceeds the peak, the claim fails on arithmetic alone, no benchmark run required.

## CLAIMS-INF-002: Keep kernel micro-benchmarks and composed-forward measurements in separate ledgers: a kernel's GB/s is not the system's tokens per second, and two harnesses' anchors are never mixed.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:inf
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": ["rust", "go"], "artifactTypes": ["inference-engine"], "predicate": "always when a performance figure cites a kernel benchmark, a component benchmark, or a reference implementation"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Each figure is labeled with its harness and its level: kernel results (K1 Q4_K at 816.5 GB/s) are reported as bandwidth only, composed decode (39.7 tok/s) as system rate, and reference numbers carry their harness name, so llama-bench's 44.31 tok/s and the server completion harness's 41.64 tok/s for the same model are never averaged, swapped, or compared as if one measurement. Prefill and decode rates are always stated separately.

Fail criteria:

A kernel bandwidth figure is presented as end-to-end speed, a composed rate silently inherits a micro-benchmark's headroom, or two harnesses' numbers for the same quantity appear in one comparison without their harness labels (the 44.31 versus 41.64 anchor mix).

How to test:

For each performance figure in the artifact, trace it to its producing command and classify it as kernel, component, composed, or reference-harness. Flag any sentence where figures from two classes support one conclusion.

## CLAIMS-INF-003: A benchmark window is valid only if the hardware was actually free and fast during it: same-window stream canary above floor, VRAM read from sysfs, and co-tenants named.

- Level: 1
- Severity if failed: critical
- Rubric ref: rubric:claims:inf
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": ["rust", "go"], "artifactTypes": ["inference-engine"], "predicate": "always when a benchmark result is offered as evidence about the engine rather than about the machine's mood"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

The run record pairs every benchmark with a stream probe from the same window at or above 637 GB/s (90 percent of the 707 GB/s reference), a VRAM watermark read from amdgpu sysfs rather than a driver summary, and the list of co-tenant GPU processes active during the window (the two Qwen3-Embedding llama-server tenants on this host are named when present). Clock-derived claims cite a source that survived the RDNA3 reporting defect (pp_dpm_mclk can read 96 MHz under load) or are dropped.

Fail criteria:

A benchmark stands with no same-window canary, with VRAM taken from a tool the run did not verify, with an unnamed co-tenant sharing the card, or with a clock figure from the known-bad sysfs node.

How to test:

Read the run record for the probe output, the sysfs VRAM reading, and the process list, checking timestamps overlap the benchmark window. Recompute the canary verdict: probe under 637 GB/s marks the window INVALID_WINDOW and every figure from it is withdrawn or rerun.

## CLAIMS-INF-004: Methodology travels with the number: prompt set, context lengths, sampling settings, and for speculative decoding the acceptance rate at every depth claimed.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:inf
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": ["rust", "go"], "artifactTypes": ["inference-engine"], "predicate": "always when a benchmark or quality figure is published outside the run that produced it"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Each published figure names its prompt set (the golden 16-prompt conformance set or another named corpus), its prefill lengths (6, 98, 254, 512, 1024 tokens where TTFT is claimed), its sampling settings, and its token budget, including known budget traps (the ATEM template's default reasoning strength high can exhaust a 512 to 1024 token budget and return empty content, which must be disclosed rather than scored as a wrong answer). Speculative claims report acceptance at each measured depth across 1, 2, 3, 4, 6, 8, 12, 16 (0.858 at depth 1, 0.541 at depth 6, collapse at 8 and beyond on the reference sweep), never a single best depth alone.

Fail criteria:

A figure appears without its prompt set or settings, a speculative rate is quoted at one depth with no acceptance rate, or empty outputs from budget exhaustion are counted as model errors.

How to test:

Take each published figure and list the methodology fields beside it; any field that cannot be filled from the artifact or its run record is a gap. For speculative figures, require the depth table and mark single-depth quotes as incomplete evidence.

## CLAIMS-INF-005: Capability claims must match the build that ships: what the README, site, or UI says the engine does is what the linked binary and compiled features actually do.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:inf
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": ["rust", "go"], "artifactTypes": ["inference-engine"], "predicate": "always when prose, a README, or a UI describes engine capabilities, supported models, or serving features"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Every capability sentence traces to a compiled artifact: a claimed GPU resident path is proven by the binary's dependency and link record (the seed defect is a README claiming the GPU path while the engine binary links only the CPU compute crate), claimed model families have a passing conformance run each, and front-door documentation describes the product that exists, in both directions (no claiming what is absent, no denying what shipped, as the panel found in the pre-fix docs).

Fail criteria:

A capability is claimed that the shipped binary does not link or the conformance suite does not cover, a feature is documented as absent after it shipped, or the proof offered is prose citing prose.

How to test:

List the capability claims, then for each one produce the build-level evidence: dependency tree or link line for the claimed path, the conformance result for the claimed family, the flag or config that enables the claimed feature. Any claim whose only evidence is another document fails.

## CLAIMS-INF-006: Vendor and spec-sheet numbers are claims, not ground truth: check them against the measured registry and retire the ones the binary refutes.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:inf
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": ["rust", "go"], "artifactTypes": ["inference-engine"], "predicate": "always when a model card, vendor PDF, or spec sheet figure is used anywhere in the artifact or its docs"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Spec-derived figures are reconciled with the measured registry (references/models/) before use: where the GLIMMER-SPEC-2026-V1 sheet claims 32768 context, 4096 MB max VRAM, and a [TOOL_CALL:...] syntax, the registry's measured values govern (131072 context from the binary header, the ATEM template's actual function-call form, VRAM from the hybrid KV computation), the conflict is recorded as an open question or a watchlist entry (WATCH-GLIMMER-SPEC-DRIFT), and registry entries carry verified_as_of and expires_on inside the 90-day staleness law.

Fail criteria:

A spec-sheet figure is used where the binary or the registry contradicts it, a registry entry is past its expires_on and still cited as current, or the drift is known and recorded nowhere.

How to test:

Diff every externally sourced constant in the artifact against the registry entry and the gguf-audit.py output for the same quantity. Check each registry file's expires_on against the run date. Confirm the drift watchlist entry exists for each known conflict.

## CLAIMS-BH-001: The 7-Question Gate: a security claim that cannot answer all seven does not stand.

- Level: 1
- Severity if failed: critical
- Rubric ref: rubric:claims:bh
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: The 7-Question Gate: a security claim that cannot answer all seven does not stand. Detection signatures in the material: Residue from bb-methodology and security-arsenal rides here: a claim reproduced by only one tool or one pass is unconfirmed; marker, body-diff, and statistical confirmation are the bundle's reproduction standards; Q1: Can an attacker use this RIGHT NOW, step by step? Requires Setup, exact Request (method URL headers body copy-paste ready), Result read/modify/delete exact data, Impact real world consequence, Cost time and capital. If step 2 cannot be written as real HTTP request, kill it; Q2: Is the impact on the program accepted impact list? Check Vulnerability Types and Out of Scope tiers Critical any-user ATO, RCE, SQLi exfil, admin bypass; High mass PII, privesc, internal SSRF with data, stored XSS all users; Medium IDOR non-critical, XSS requiring click; Low non-sensitive disclosure, clickjacking with PoC. Listed exclusion kills it; Q3: Is the root cause in an in-scope asset? Production in-scope domain, not internal, staging/dev unless in scope, not third party service the company merely uses; Q4: Does it require privileged access an attacker cannot realistically get? Admin can do X kills it, non-admin doing admin-only is valid, physical/MFA device usually invalid, compromised victim premise low at best; Q5: Is this already known or accepted behavior? Search disclosed reports, GitHub issues, changelog, API/design docs for intended behavior. Acknowledged design kills it; Q6: Can you prove impact beyond technically possible? XSS needs cookie theft or hijack not alert, SSRF needs internal data not DNS ping, SQLi needs data exfil not error, IDOR needs other user data not 200. Only technically possible downgrades, not kills; Q7: Is this a known-invalid bug class? Check Never Submit list without chain: missing CSP/HSTS/SPF/DKIM/DMARC, GraphQL introspection alone, banner disclosure without exploit, clickjacking non-sensitive, tabnabbing, CSV injection without execution, CORS wildcard without credential exfil, logout CSRF, self-XSS, open redirect alone, OAuth secret in mobile app, SSRF DNS only, host header alone, rate limit non-critical, session not invalidated, concurrent sessions, internal IP in error, mixed content, weak ciphers, missing cookie flags alone, broken links, autocomplete, pre-account takeover; Layer ordering trap: validation 400 on malformed body does not prove auth bypass because sanitiser/parser may run before auth; retest with minimal well-formed body, input-shape errors are parser, domain-field errors on well-formed body are signal; Conditionally valid only with chain: open redirect plus OAuth code theft, CORS plus credentialed PII exfil, CSRF plus sensitive action, SSRF DNS plus internal data, host header plus reset poisoning, subdomain takeover plus OAuth redirect, GraphQL introspection plus auth bypass or IDOR, and similar table; Pre-Severity Gate for Critical/High: full chain validated not one primitive, concrete attacker takeaway in one sentence, reproduced end to end twice, no remaining inheritance/signature/audience gate, program has not capped this class before. Evidence a finding under this item must carry: Completed Q1 template with copy-paste HTTP request and response showing exact data; 4 pre-submission gates: Reality, Impact, Deduplication (Hacktivity, GitHub, disclosed reports, changelog), Report Quality with title formula, CVSS 3.1 and concrete fix; Body diff, OOB, marker and statistical evidence per discipline rules; retraction appendix entry if finding fails reproduction with original signal, disproving evidence, why it looked like a bug, date. A finding resting on less does not survive. Shapes that are not findings under this item: Validation error on malformed body mistaken for auth bypass; URL echo, word collision marker, server policy mistaken for state oracle, 200 with byte-identical body, single sample timing outlier; JWT alg none primitive labelled Critical while issuer trust check still rejects unsigned tokens. Pattern substance adapted from Claude-BugHunter by Sachin Sharma (content CC BY 4.0, https://github.com/elementalsouls/Claude-BugHunter at commit 42bd4625d5cd4d206fbb468f0cd7a2e9cf1ef54f), skill triage-validation; payload strings and live-target operating steps do not transfer, only defect shapes, false-positive shapes, and proof standards.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: The 7-Question Gate: a security claim that cannot answer all seven does not stand. Detection signatures in the material: Residue from bb-methodology and security-arsenal rides here: a claim reproduced by only one tool or one pass is unconfirmed; marker, body-diff, and statistical confirmation are the bundle's reproduction standards; Q1: Can an attacker use this RIGHT NOW, step by step? Requires Setup, exact Request (method URL headers body copy-paste ready), Result read/modify/delete exact data, Impact real world consequence, Cost time and capital. If step 2 cannot be written as real HTTP request, kill it; Q2: Is the impact on the program accepted impact list? Check Vulnerability Types and Out of Scope tiers Critical any-user ATO, RCE, SQLi exfil, admin bypass; High mass PII, privesc, internal SSRF with data, stored XSS all users; Medium IDOR non-critical, XSS requiring click; Low non-sensitive disclosure, clickjacking with PoC. Listed exclusion kills it; Q3: Is the root cause in an in-scope asset? Production in-scope domain, not internal, staging/dev unless in scope, not third party service the company merely uses; Q4: Does it require privileged access an attacker cannot realistically get? Admin can do X kills it, non-admin doing admin-only is valid, physical/MFA device usually invalid, compromised victim premise low at best; Q5: Is this already known or accepted behavior? Search disclosed reports, GitHub issues, changelog, API/design docs for intended behavior. Acknowledged design kills it; Q6: Can you prove impact beyond technically possible? XSS needs cookie theft or hijack not alert, SSRF needs internal data not DNS ping, SQLi needs data exfil not error, IDOR needs other user data not 200. Only technically possible downgrades, not kills; Q7: Is this a known-invalid bug class? Check Never Submit list without chain: missing CSP/HSTS/SPF/DKIM/DMARC, GraphQL introspection alone, banner disclosure without exploit, clickjacking non-sensitive, tabnabbing, CSV injection without execution, CORS wildcard without credential exfil, logout CSRF, self-XSS, open redirect alone, OAuth secret in mobile app, SSRF DNS only, host header alone, rate limit non-critical, session not invalidated, concurrent sessions, internal IP in error, mixed content, weak ciphers, missing cookie flags alone, broken links, autocomplete, pre-account takeover; Layer ordering trap: validation 400 on malformed body does not prove auth bypass because sanitiser/parser may run before auth; retest with minimal well-formed body, input-shape errors are parser, domain-field errors on well-formed body are signal; Conditionally valid only with chain: open redirect plus OAuth code theft, CORS plus credentialed PII exfil, CSRF plus sensitive action, SSRF DNS plus internal data, host header plus reset poisoning, subdomain takeover plus OAuth redirect, GraphQL introspection plus auth bypass or IDOR, and similar table; Pre-Severity Gate for Critical/High: full chain validated not one primitive, concrete attacker takeaway in one sentence, reproduced end to end twice, no remaining inheritance/signature/audience gate, program has not capped this class before. Evidence a finding under this item must carry: Completed Q1 template with copy-paste HTTP request and response showing exact data; 4 pre-submission gates: Reality, Impact, Deduplication (Hacktivity, GitHub, disclosed reports, changelog), Report Quality with title formula, CVSS 3.1 and concrete fix; Body diff, OOB, marker and statistical evidence per discipline rules; retraction appendix entry if finding fails reproduction with original signal, disproving evidence, why it looked like a bug, date. A finding resting on less does not survive. Shapes that are not findings under this item: Validation error on malformed body mistaken for auth bypass; URL echo, word collision marker, server policy mistaken for state oracle, 200 with byte-identical body, single sample timing outlier; JWT alg none primitive labelled Critical while issuer trust check still rejects unsigned tokens. Pattern substance adapted from Claude-BugHunter by Sachin Sharma (content CC BY 4.0, https://github.com/elementalsouls/Claude-BugHunter at commit 42bd4625d5cd4d206fbb468f0cd7a2e9cf1ef54f), skill triage-validation; payload strings and live-target operating steps do not transfer, only defect shapes, false-positive shapes, and proof standards.

How to test:

Inspect the artifact against: The 7-Question Gate: a security claim that cannot answer all seven does not stand. Detection signatures in the material: Residue from bb-methodology and security-arsenal rides here: a claim reproduced by only one tool or one pass is unconfirmed; marker, body-diff, and statistical confirmation are the bundle's reproduction standards; Q1: Can an attacker use this RIGHT NOW, step by step? Requires Setup, exact Request (method URL headers body copy-paste ready), Result read/modify/delete exact data, Impact real world consequence, Cost time and capital. If step 2 cannot be written as real HTTP request, kill it; Q2: Is the impact on the program accepted impact list? Check Vulnerability Types and Out of Scope tiers Critical any-user ATO, RCE, SQLi exfil, admin bypass; High mass PII, privesc, internal SSRF with data, stored XSS all users; Medium IDOR non-critical, XSS requiring click; Low non-sensitive disclosure, clickjacking with PoC. Listed exclusion kills it; Q3: Is the root cause in an in-scope asset? Production in-scope domain, not internal, staging/dev unless in scope, not third party service the company merely uses; Q4: Does it require privileged access an attacker cannot realistically get? Admin can do X kills it, non-admin doing admin-only is valid, physical/MFA device usually invalid, compromised victim premise low at best; Q5: Is this already known or accepted behavior? Search disclosed reports, GitHub issues, changelog, API/design docs for intended behavior. Acknowledged design kills it; Q6: Can you prove impact beyond technically possible? XSS needs cookie theft or hijack not alert, SSRF needs internal data not DNS ping, SQLi needs data exfil not error, IDOR needs other user data not 200. Only technically possible downgrades, not kills; Q7: Is this a known-invalid bug class? Check Never Submit list without chain: missing CSP/HSTS/SPF/DKIM/DMARC, GraphQL introspection alone, banner disclosure without exploit, clickjacking non-sensitive, tabnabbing, CSV injection without execution, CORS wildcard without credential exfil, logout CSRF, self-XSS, open redirect alone, OAuth secret in mobile app, SSRF DNS only, host header alone, rate limit non-critical, session not invalidated, concurrent sessions, internal IP in error, mixed content, weak ciphers, missing cookie flags alone, broken links, autocomplete, pre-account takeover; Layer ordering trap: validation 400 on malformed body does not prove auth bypass because sanitiser/parser may run before auth; retest with minimal well-formed body, input-shape errors are parser, domain-field errors on well-formed body are signal; Conditionally valid only with chain: open redirect plus OAuth code theft, CORS plus credentialed PII exfil, CSRF plus sensitive action, SSRF DNS plus internal data, host header plus reset poisoning, subdomain takeover plus OAuth redirect, GraphQL introspection plus auth bypass or IDOR, and similar table; Pre-Severity Gate for Critical/High: full chain validated not one primitive, concrete attacker takeaway in one sentence, reproduced end to end twice, no remaining inheritance/signature/audience gate, program has not capped this class before. Evidence a finding under this item must carry: Completed Q1 template with copy-paste HTTP request and response showing exact data; 4 pre-submission gates: Reality, Impact, Deduplication (Hacktivity, GitHub, disclosed reports, changelog), Report Quality with title formula, CVSS 3.1 and concrete fix; Body diff, OOB, marker and statistical evidence per discipline rules; retraction appendix entry if finding fails reproduction with original signal, disproving evidence, why it looked like a bug, date. A finding resting on less does not survive. Shapes that are not findings under this item: Validation error on malformed body mistaken for auth bypass; URL echo, word collision marker, server policy mistaken for state oracle, 200 with byte-identical body, single sample timing outlier; JWT alg none primitive labelled Critical while issuer trust check still rejects unsigned tokens. Pattern substance adapted from Claude-BugHunter by Sachin Sharma (content CC BY 4.0, https://github.com/elementalsouls/Claude-BugHunter at commit 42bd4625d5cd4d206fbb468f0cd7a2e9cf1ef54f), skill triage-validation; payload strings and live-target operating steps do not transfer, only defect shapes, false-positive shapes, and proof standards.

## CLAIMS-BH-002: Evidence hygiene: security evidence that leaks secrets or people, or cannot be rechecked, is not evidence.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:bh
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Evidence hygiene: security evidence that leaks secrets or people, or cannot be rechecked, is not evidence. Detection signatures in the material: Always redact your-account secrets even in private attachments: session cookie, csrf token bound to session, Authorization Bearer/JWT, Cookie and Set-Cookie session values; Redact other-user PII unless demonstrating cross-account impact, and even then minimize: full name, email local part, phone last 7, address below city, DOB year, government IDs fully, faces in profile photos, correlatable account IDs; Leave visible triager-useful metadata: trace IDs, request IDs, timestamps, your test UID/email, GraphQL operation names, response shapes, JSON key names and field types with values replaced by REDACTED markers; HAR must be sanitized with jq stripping cookie, authorization, x-csrf-token, set-cookie and all cookie values, then verified by grep before attaching; response bodies with victim PII need extra gsub stripping; Screenshot hygiene: never capture Network Headers panel, Burp request panel with cookie, Copy as cURL, DevTools Storage Cookies tab, or URL bar with session token; prefer credentials include console PoC so cookies never appear, hide Burp divider, show only Intruder Results table columns; Throwaway test password may appear only if rotated immediately after submission; post-submission rotate session by logout/login and change password, keep unredacted artifacts private only, never email them, never post finding publicly. Evidence a finding under this item must carry: Pre-screenshot and post-capture checklists completed, screenshot inspected at full resolution for cookie name and first 6 chars of value; Sanitized HAR plus verification grep output; 5-screenshot pattern for state-change findings: pre-state verify, bug, post-state negative, post-state positive, out-of-band notification check, with numbered hyphenated filenames referenced in report. A finding resting on less does not survive. Shapes that are not findings under this item: Cloudflare __cf_bm, _cfuvid and analytics ajs_anonymous_id, _ga cookies are not session bearing and are safe visible; Scanner Issues panel summaries are generally safe, unlike Proxy history full pairs. Pattern substance adapted from Claude-BugHunter by Sachin Sharma (content CC BY 4.0, https://github.com/elementalsouls/Claude-BugHunter at commit 42bd4625d5cd4d206fbb468f0cd7a2e9cf1ef54f), skill evidence-hygiene; payload strings and live-target operating steps do not transfer, only defect shapes, false-positive shapes, and proof standards.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Evidence hygiene: security evidence that leaks secrets or people, or cannot be rechecked, is not evidence. Detection signatures in the material: Always redact your-account secrets even in private attachments: session cookie, csrf token bound to session, Authorization Bearer/JWT, Cookie and Set-Cookie session values; Redact other-user PII unless demonstrating cross-account impact, and even then minimize: full name, email local part, phone last 7, address below city, DOB year, government IDs fully, faces in profile photos, correlatable account IDs; Leave visible triager-useful metadata: trace IDs, request IDs, timestamps, your test UID/email, GraphQL operation names, response shapes, JSON key names and field types with values replaced by REDACTED markers; HAR must be sanitized with jq stripping cookie, authorization, x-csrf-token, set-cookie and all cookie values, then verified by grep before attaching; response bodies with victim PII need extra gsub stripping; Screenshot hygiene: never capture Network Headers panel, Burp request panel with cookie, Copy as cURL, DevTools Storage Cookies tab, or URL bar with session token; prefer credentials include console PoC so cookies never appear, hide Burp divider, show only Intruder Results table columns; Throwaway test password may appear only if rotated immediately after submission; post-submission rotate session by logout/login and change password, keep unredacted artifacts private only, never email them, never post finding publicly. Evidence a finding under this item must carry: Pre-screenshot and post-capture checklists completed, screenshot inspected at full resolution for cookie name and first 6 chars of value; Sanitized HAR plus verification grep output; 5-screenshot pattern for state-change findings: pre-state verify, bug, post-state negative, post-state positive, out-of-band notification check, with numbered hyphenated filenames referenced in report. A finding resting on less does not survive. Shapes that are not findings under this item: Cloudflare __cf_bm, _cfuvid and analytics ajs_anonymous_id, _ga cookies are not session bearing and are safe visible; Scanner Issues panel summaries are generally safe, unlike Proxy history full pairs. Pattern substance adapted from Claude-BugHunter by Sachin Sharma (content CC BY 4.0, https://github.com/elementalsouls/Claude-BugHunter at commit 42bd4625d5cd4d206fbb468f0cd7a2e9cf1ef54f), skill evidence-hygiene; payload strings and live-target operating steps do not transfer, only defect shapes, false-positive shapes, and proof standards.

How to test:

Inspect the artifact against: Evidence hygiene: security evidence that leaks secrets or people, or cannot be rechecked, is not evidence. Detection signatures in the material: Always redact your-account secrets even in private attachments: session cookie, csrf token bound to session, Authorization Bearer/JWT, Cookie and Set-Cookie session values; Redact other-user PII unless demonstrating cross-account impact, and even then minimize: full name, email local part, phone last 7, address below city, DOB year, government IDs fully, faces in profile photos, correlatable account IDs; Leave visible triager-useful metadata: trace IDs, request IDs, timestamps, your test UID/email, GraphQL operation names, response shapes, JSON key names and field types with values replaced by REDACTED markers; HAR must be sanitized with jq stripping cookie, authorization, x-csrf-token, set-cookie and all cookie values, then verified by grep before attaching; response bodies with victim PII need extra gsub stripping; Screenshot hygiene: never capture Network Headers panel, Burp request panel with cookie, Copy as cURL, DevTools Storage Cookies tab, or URL bar with session token; prefer credentials include console PoC so cookies never appear, hide Burp divider, show only Intruder Results table columns; Throwaway test password may appear only if rotated immediately after submission; post-submission rotate session by logout/login and change password, keep unredacted artifacts private only, never email them, never post finding publicly. Evidence a finding under this item must carry: Pre-screenshot and post-capture checklists completed, screenshot inspected at full resolution for cookie name and first 6 chars of value; Sanitized HAR plus verification grep output; 5-screenshot pattern for state-change findings: pre-state verify, bug, post-state negative, post-state positive, out-of-band notification check, with numbered hyphenated filenames referenced in report. A finding resting on less does not survive. Shapes that are not findings under this item: Cloudflare __cf_bm, _cfuvid and analytics ajs_anonymous_id, _ga cookies are not session bearing and are safe visible; Scanner Issues panel summaries are generally safe, unlike Proxy history full pairs. Pattern substance adapted from Claude-BugHunter by Sachin Sharma (content CC BY 4.0, https://github.com/elementalsouls/Claude-BugHunter at commit 42bd4625d5cd4d206fbb468f0cd7a2e9cf1ef54f), skill evidence-hygiene; payload strings and live-target operating steps do not transfer, only defect shapes, false-positive shapes, and proof standards.

## CLAIMS-BH-003: Severity calibration: a security finding severity follows demonstrated impact on the VRT shape, not adjectives.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:bh
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Severity calibration: a security finding severity follows demonstrated impact on the VRT shape, not adjectives. Detection signatures in the material: Red-team deliverable discipline (redteam-report-template): a client-facing finding carries Subject, Observations, Description, Impact, Recommendation, and Proof of Concept; impact is stated as concrete attacker outcomes tied to the business, never generic confidentiality-integrity-availability language; a finding that stopped reproducing mid-engagement is reported with its status, not retracted; recon observations are not findings; VRT selection: search in order bug class, data category exposed, control bypassed, endpoint type, generic parent; pick highest severity match that still accurately describes bug, never misrepresent to gain default; fallback Server Security Misconfiguration Other or Broken Access Control Other with VRT mapping note; Common mappings: ATO via missing 2FA on password change to Broken Auth 2FA Bypass P-level, password oracle no rate limit to Authentication Bypass Other, GraphQL introspection/APQ bypass to Server Misconfig Other, username to real name PII to Sensitive Data Exposure PII Leakage, email/SMS pumping to No Rate Limiting on Email/SMS Triggering form, token brute force to Authentication Bypass Other; Manual severity override when chain outcome higher than standalone, VRT approximate, program Focus Areas list outcome higher, or data class more sensitive than VRT example; reserve P1 for ATO without interaction, RCE, mass PII, fund theft; stolen cookie premise chain files primitive at P3 not P1; Severity request paragraph must be first body section with literal opening, chosen VRT and its default P and dollar range, requested P standalone or in chain with submission UUID, and numbered impact axes citing Focus Areas; OOS rebuttals: rate limit exclusion only for non-authentication endpoints so auth endpoint is in scope, debug info framing fails when gate is authorization control and impact is mutation surface unlock, user enumeration exclusion only for low-risk insignificant data so real name/photo/SSN/phone defeating recovery controls is PII disclosure, theoretical exclusion fails with end-to-end PoC; Never use could potentially, could be used to, may allow, seems to, appears to; either prove it does the thing or downgrade claim to what was demonstrated; Title formula: Bug Class in Exact Endpoint/Feature allows attacker role to impact victim scope; vague titles like IDOR vulnerability found are defects; Severity decision guide: Critical P1 any-user ATO without interaction, RCE, SQLi full DB, admin auth bypass, SSRF to cloud metadata IAM exfil; High P2 mass PII, user to admin privesc, SSRF internal with data, stored XSS all users sensitive, payment bypass unlimited; Medium P3 IDOR non-critical specific user, XSS low sensitivity requiring interaction, CSRF important non-critical, OTP rate bypass with effort; Low P4 non-sensitive disclosure, clickjacking sensitive with PoC, CORS limited data; Typical CVSS 3.1: IDOR read PII 6.5 Medium, IDOR write/delete 7.5 High, auth bypass admin 9.8 Critical, stored XSS 5.4 to 8.8, SQLi exfil 8.6 High in this skill (9.1 in triage), SSRF cloud metadata 9.1 Critical, race double spend 7.5, GraphQL auth bypass 8.7, JWT none 9.1; CVSS 4.0 examples unauth RCE 10.0, IDOR read 6.9, stored XSS admin 8.2, SSRF metadata 8.7; Severity self-assessment raises for PII/health/financial of others, ATO or privesc, zero victim interaction, all users affected, remote without internal access. Evidence a finding under this item must carry: Chosen VRT, auto-suggested severity from current form for this program (defaults are not fixed constants and programs remap them), Technical Severity field, severity request paragraph; Chain filing order primitives first at standalone severity with UUIDs, consumer next at chained severity, primitives edited to backfill consumer UUID, independent fix surfaces per one fix one bounty; Bugcrowdninja alias account, account state restored after PoC and documented, cookie/session rotated after submission, QA vs prod target selection with QA disclaimer if tested on QA; Impact-first first sentence, exact copy-paste HTTP request and response, two test accounts, CVSS vector and score matching impact, 1 to 2 sentence concrete fix, under 600 words; 60-second checklist: title formula, steps, response evidence, reproducible from fresh state, no theoretical language; Downgrade counters grounded in free account only, quantified users/PII/dollars, hacktivity search, documentation demand, business impact beyond CVSS. A finding resting on less does not survive. Shapes that are not findings under this item: Filing theoretical API behavior without end-to-end proof is itself barred; do not file; Misrepresenting VRT to inflate default, claiming each chain primitive independently P1, batch filing all findings in minutes; Theoretical chains claimed without end-to-end demonstration; Overclaimed severity mismatched to described impact; Platform mismatch: narrative H1 style on Bugcrowd missing VRT, or structured style misapplied. Pattern substance adapted from Claude-BugHunter by Sachin Sharma (content CC BY 4.0, https://github.com/elementalsouls/Claude-BugHunter at commit 42bd4625d5cd4d206fbb468f0cd7a2e9cf1ef54f), skill bugcrowd-reporting, report-writing, and redteam-report-template; payload strings and live-target operating steps do not transfer, only defect shapes, false-positive shapes, and proof standards.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Severity calibration: a security finding severity follows demonstrated impact on the VRT shape, not adjectives. Detection signatures in the material: Red-team deliverable discipline (redteam-report-template): a client-facing finding carries Subject, Observations, Description, Impact, Recommendation, and Proof of Concept; impact is stated as concrete attacker outcomes tied to the business, never generic confidentiality-integrity-availability language; a finding that stopped reproducing mid-engagement is reported with its status, not retracted; recon observations are not findings; VRT selection: search in order bug class, data category exposed, control bypassed, endpoint type, generic parent; pick highest severity match that still accurately describes bug, never misrepresent to gain default; fallback Server Security Misconfiguration Other or Broken Access Control Other with VRT mapping note; Common mappings: ATO via missing 2FA on password change to Broken Auth 2FA Bypass P-level, password oracle no rate limit to Authentication Bypass Other, GraphQL introspection/APQ bypass to Server Misconfig Other, username to real name PII to Sensitive Data Exposure PII Leakage, email/SMS pumping to No Rate Limiting on Email/SMS Triggering form, token brute force to Authentication Bypass Other; Manual severity override when chain outcome higher than standalone, VRT approximate, program Focus Areas list outcome higher, or data class more sensitive than VRT example; reserve P1 for ATO without interaction, RCE, mass PII, fund theft; stolen cookie premise chain files primitive at P3 not P1; Severity request paragraph must be first body section with literal opening, chosen VRT and its default P and dollar range, requested P standalone or in chain with submission UUID, and numbered impact axes citing Focus Areas; OOS rebuttals: rate limit exclusion only for non-authentication endpoints so auth endpoint is in scope, debug info framing fails when gate is authorization control and impact is mutation surface unlock, user enumeration exclusion only for low-risk insignificant data so real name/photo/SSN/phone defeating recovery controls is PII disclosure, theoretical exclusion fails with end-to-end PoC; Never use could potentially, could be used to, may allow, seems to, appears to; either prove it does the thing or downgrade claim to what was demonstrated; Title formula: Bug Class in Exact Endpoint/Feature allows attacker role to impact victim scope; vague titles like IDOR vulnerability found are defects; Severity decision guide: Critical P1 any-user ATO without interaction, RCE, SQLi full DB, admin auth bypass, SSRF to cloud metadata IAM exfil; High P2 mass PII, user to admin privesc, SSRF internal with data, stored XSS all users sensitive, payment bypass unlimited; Medium P3 IDOR non-critical specific user, XSS low sensitivity requiring interaction, CSRF important non-critical, OTP rate bypass with effort; Low P4 non-sensitive disclosure, clickjacking sensitive with PoC, CORS limited data; Typical CVSS 3.1: IDOR read PII 6.5 Medium, IDOR write/delete 7.5 High, auth bypass admin 9.8 Critical, stored XSS 5.4 to 8.8, SQLi exfil 8.6 High in this skill (9.1 in triage), SSRF cloud metadata 9.1 Critical, race double spend 7.5, GraphQL auth bypass 8.7, JWT none 9.1; CVSS 4.0 examples unauth RCE 10.0, IDOR read 6.9, stored XSS admin 8.2, SSRF metadata 8.7; Severity self-assessment raises for PII/health/financial of others, ATO or privesc, zero victim interaction, all users affected, remote without internal access. Evidence a finding under this item must carry: Chosen VRT, auto-suggested severity from current form for this program (defaults are not fixed constants and programs remap them), Technical Severity field, severity request paragraph; Chain filing order primitives first at standalone severity with UUIDs, consumer next at chained severity, primitives edited to backfill consumer UUID, independent fix surfaces per one fix one bounty; Bugcrowdninja alias account, account state restored after PoC and documented, cookie/session rotated after submission, QA vs prod target selection with QA disclaimer if tested on QA; Impact-first first sentence, exact copy-paste HTTP request and response, two test accounts, CVSS vector and score matching impact, 1 to 2 sentence concrete fix, under 600 words; 60-second checklist: title formula, steps, response evidence, reproducible from fresh state, no theoretical language; Downgrade counters grounded in free account only, quantified users/PII/dollars, hacktivity search, documentation demand, business impact beyond CVSS. A finding resting on less does not survive. Shapes that are not findings under this item: Filing theoretical API behavior without end-to-end proof is itself barred; do not file; Misrepresenting VRT to inflate default, claiming each chain primitive independently P1, batch filing all findings in minutes; Theoretical chains claimed without end-to-end demonstration; Overclaimed severity mismatched to described impact; Platform mismatch: narrative H1 style on Bugcrowd missing VRT, or structured style misapplied. Pattern substance adapted from Claude-BugHunter by Sachin Sharma (content CC BY 4.0, https://github.com/elementalsouls/Claude-BugHunter at commit 42bd4625d5cd4d206fbb468f0cd7a2e9cf1ef54f), skill bugcrowd-reporting, report-writing, and redteam-report-template; payload strings and live-target operating steps do not transfer, only defect shapes, false-positive shapes, and proof standards.

How to test:

Inspect the artifact against: Severity calibration: a security finding severity follows demonstrated impact on the VRT shape, not adjectives. Detection signatures in the material: Red-team deliverable discipline (redteam-report-template): a client-facing finding carries Subject, Observations, Description, Impact, Recommendation, and Proof of Concept; impact is stated as concrete attacker outcomes tied to the business, never generic confidentiality-integrity-availability language; a finding that stopped reproducing mid-engagement is reported with its status, not retracted; recon observations are not findings; VRT selection: search in order bug class, data category exposed, control bypassed, endpoint type, generic parent; pick highest severity match that still accurately describes bug, never misrepresent to gain default; fallback Server Security Misconfiguration Other or Broken Access Control Other with VRT mapping note; Common mappings: ATO via missing 2FA on password change to Broken Auth 2FA Bypass P-level, password oracle no rate limit to Authentication Bypass Other, GraphQL introspection/APQ bypass to Server Misconfig Other, username to real name PII to Sensitive Data Exposure PII Leakage, email/SMS pumping to No Rate Limiting on Email/SMS Triggering form, token brute force to Authentication Bypass Other; Manual severity override when chain outcome higher than standalone, VRT approximate, program Focus Areas list outcome higher, or data class more sensitive than VRT example; reserve P1 for ATO without interaction, RCE, mass PII, fund theft; stolen cookie premise chain files primitive at P3 not P1; Severity request paragraph must be first body section with literal opening, chosen VRT and its default P and dollar range, requested P standalone or in chain with submission UUID, and numbered impact axes citing Focus Areas; OOS rebuttals: rate limit exclusion only for non-authentication endpoints so auth endpoint is in scope, debug info framing fails when gate is authorization control and impact is mutation surface unlock, user enumeration exclusion only for low-risk insignificant data so real name/photo/SSN/phone defeating recovery controls is PII disclosure, theoretical exclusion fails with end-to-end PoC; Never use could potentially, could be used to, may allow, seems to, appears to; either prove it does the thing or downgrade claim to what was demonstrated; Title formula: Bug Class in Exact Endpoint/Feature allows attacker role to impact victim scope; vague titles like IDOR vulnerability found are defects; Severity decision guide: Critical P1 any-user ATO without interaction, RCE, SQLi full DB, admin auth bypass, SSRF to cloud metadata IAM exfil; High P2 mass PII, user to admin privesc, SSRF internal with data, stored XSS all users sensitive, payment bypass unlimited; Medium P3 IDOR non-critical specific user, XSS low sensitivity requiring interaction, CSRF important non-critical, OTP rate bypass with effort; Low P4 non-sensitive disclosure, clickjacking sensitive with PoC, CORS limited data; Typical CVSS 3.1: IDOR read PII 6.5 Medium, IDOR write/delete 7.5 High, auth bypass admin 9.8 Critical, stored XSS 5.4 to 8.8, SQLi exfil 8.6 High in this skill (9.1 in triage), SSRF cloud metadata 9.1 Critical, race double spend 7.5, GraphQL auth bypass 8.7, JWT none 9.1; CVSS 4.0 examples unauth RCE 10.0, IDOR read 6.9, stored XSS admin 8.2, SSRF metadata 8.7; Severity self-assessment raises for PII/health/financial of others, ATO or privesc, zero victim interaction, all users affected, remote without internal access. Evidence a finding under this item must carry: Chosen VRT, auto-suggested severity from current form for this program (defaults are not fixed constants and programs remap them), Technical Severity field, severity request paragraph; Chain filing order primitives first at standalone severity with UUIDs, consumer next at chained severity, primitives edited to backfill consumer UUID, independent fix surfaces per one fix one bounty; Bugcrowdninja alias account, account state restored after PoC and documented, cookie/session rotated after submission, QA vs prod target selection with QA disclaimer if tested on QA; Impact-first first sentence, exact copy-paste HTTP request and response, two test accounts, CVSS vector and score matching impact, 1 to 2 sentence concrete fix, under 600 words; 60-second checklist: title formula, steps, response evidence, reproducible from fresh state, no theoretical language; Downgrade counters grounded in free account only, quantified users/PII/dollars, hacktivity search, documentation demand, business impact beyond CVSS. A finding resting on less does not survive. Shapes that are not findings under this item: Filing theoretical API behavior without end-to-end proof is itself barred; do not file; Misrepresenting VRT to inflate default, claiming each chain primitive independently P1, batch filing all findings in minutes; Theoretical chains claimed without end-to-end demonstration; Overclaimed severity mismatched to described impact; Platform mismatch: narrative H1 style on Bugcrowd missing VRT, or structured style misapplied. Pattern substance adapted from Claude-BugHunter by Sachin Sharma (content CC BY 4.0, https://github.com/elementalsouls/Claude-BugHunter at commit 42bd4625d5cd4d206fbb468f0cd7a2e9cf1ef54f), skill bugcrowd-reporting, report-writing, and redteam-report-template; payload strings and live-target operating steps do not transfer, only defect shapes, false-positive shapes, and proof standards.

## CLAIMS-DP-001: Location claims honesty: product and office copy describes client-reported location checks as a deterrent, not as proof of presence.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:claims:dp
- Status: active
- Evidence types: source-quote
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "claims"}

Pass criteria:

Evidence shows the check holds: Location claims honesty: product pages, office documents, and in-app copy describe client-reported location checks as what they are, a deterrent that raises the cost of faking a location, not proof that a person was somewhere, because a customer or an office relying on the stronger word makes decisions the check cannot support. Detection signatures in the material: copy calling a clock-in or job-site location verified, proven, or guaranteed where the underlying check is client-reported or graded unverified; a help or sales page promising proof of presence with no mention of attestation grades. Evidence a finding under this item must carry: the copy quoted, and the grade the underlying implementation actually records for the event the copy describes. False-positive shapes that must not be flagged: copy that says deterrent, helps prevent, or discourages; and proof language attached to a device-attested grade the implementation genuinely verifies.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Location claims honesty: product pages, office documents, and in-app copy describe client-reported location checks as what they are, a deterrent that raises the cost of faking a location, not proof that a person was somewhere, because a customer or an office relying on the stronger word makes decisions the check cannot support. Detection signatures in the material: copy calling a clock-in or job-site location verified, proven, or guaranteed where the underlying check is client-reported or graded unverified; a help or sales page promising proof of presence with no mention of attestation grades. Evidence a finding under this item must carry: the copy quoted, and the grade the underlying implementation actually records for the event the copy describes. False-positive shapes that must not be flagged: copy that says deterrent, helps prevent, or discourages; and proof language attached to a device-attested grade the implementation genuinely verifies.

How to test:

Inspect the artifact against: the product and office copy describing location checks. Copy calling client-reported location proof of presence fails; copy calling it a deterrent passes.
