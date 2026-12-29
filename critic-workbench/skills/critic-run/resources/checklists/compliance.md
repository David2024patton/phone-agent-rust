# compliance checklist

Lens: compliance  
Checklist version: 1.4.0  
Items: 53

Verbatim rendering of the bundled JSON beside this file. The JSON is the source of truth.

## COMPLIANCE-TME-001: Scope first.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:tme
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Scope first. Name the frameworks in play for THIS artifact or system from the product table below, and the personal or regulated data types in scope (emails, customer records, payments, student data, health, none). Never audit "all frameworks" by default.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Scope first. Name the frameworks in play for THIS artifact or system from the product table below, and the personal or regulated data types in scope (emails, customer records, payments, student data, health, none). Never audit "all frameworks" by default.

How to test:

Inspect the artifact against: Scope first. Name the frameworks in play for THIS artifact or system from the product table below, and the personal or regulated data types in scope (emails, customer records, payments, student data, health, none). Never audit "all frameworks" by default.

## COMPLIANCE-TME-002: Evidence per control.

- Level: 1
- Severity if failed: critical
- Rubric ref: rubric:compliance:tme
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Evidence per control. For every control in the library: cite the enforcing code with file:line, the config with its file, the live check with its output, or mark it ABSENT. A policy document with no enforcing code is a finding, not evidence. Never grade a control PASS on intent.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Evidence per control. For every control in the library: cite the enforcing code with file:line, the config with its file, the live check with its output, or mark it ABSENT. A policy document with no enforcing code is a finding, not evidence. Never grade a control PASS on intent.

How to test:

Inspect the artifact against: Evidence per control. For every control in the library: cite the enforcing code with file:line, the config with its file, the live check with its output, or mark it ABSENT. A policy document with no enforcing code is a finding, not evidence. Never grade a control PASS on intent.

## COMPLIANCE-TME-003: One matrix, many frameworks.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:tme
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: One matrix, many frameworks. Use the shared library so each verified control fills every framework column it maps to (the EasyAudit lesson, their own docs: implement a control once, it satisfies every framework that asks). Verdicts per framework column: PASS, GAP, INHERITED (cloud provider, named), NOT-APPLICABLE (with the reason).

Fail criteria:

Evidence shows the check fails or no evidence is produced for: One matrix, many frameworks. Use the shared library so each verified control fills every framework column it maps to (the EasyAudit lesson, their own docs: implement a control once, it satisfies every framework that asks). Verdicts per framework column: PASS, GAP, INHERITED (cloud provider, named), NOT-APPLICABLE (with the reason).

How to test:

Inspect the artifact against: One matrix, many frameworks. Use the shared library so each verified control fills every framework column it maps to (the EasyAudit lesson, their own docs: implement a control once, it satisfies every framework that asks). Verdicts per framework column: PASS, GAP, INHERITED (cloud provider, named), NOT-APPLICABLE (with the reason).

## COMPLIANCE-TME-004: Severity, deterministic.

- Level: 2
- Severity if failed: high
- Rubric ref: rubric:compliance:tme
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Every finding's severity follows the deterministic scale in the item text (absent governing control is Critical, unenforced or unmonitored is High, no evidence trail is Medium, documentation drift is Low), and the scale is quoted in the report.

Fail criteria:

A severity is assigned off-scale, or regulated or personal data is processed with an absent governing control and the finding is graded below Critical.

How to test:

Inspect the artifact against: Severity, deterministic. Critical: regulated or personal data processed with the governing control ABSENT (no consent, no deletion path, no access control). High: control exists but is unenforced or unmonitored. Medium: enforced but leaves no evidence trail. Low: documentation drift.

## COMPLIANCE-TME-005: Smallest fix per gap, tied to a module seam, plus the owner. Every GAP line says which framework columns it closes when fixed.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:tme
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Smallest fix per gap, tied to a module seam, plus the owner. Every GAP line says which framework columns it closes when fixed.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Smallest fix per gap, tied to a module seam, plus the owner. Every GAP line says which framework columns it closes when fixed.

How to test:

Inspect the artifact against: Smallest fix per gap, tied to a module seam, plus the owner. Every GAP line says which framework columns it closes when fixed.

## COMPLIANCE-TME-006: Honest labeling, every report: "readiness audit, not certification

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:tme
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Honest labeling, every report: "readiness audit, not certification; an independent auditor issues the certificate." Never imply a passed audit here equals compliance.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Honest labeling, every report: "readiness audit, not certification; an independent auditor issues the certificate." Never imply a passed audit here equals compliance.

How to test:

Inspect the artifact against: Honest labeling, every report: "readiness audit, not certification; an independent auditor issues the certificate." Never imply a passed audit here equals compliance.

## COMPLIANCE-PSD-001: AlphaFlux (multi-tenant SaaS, payments, customer data): SOC 2, GDPR, CCPA now; PCI-DSS scope via the hosted processor (SAQ-A) documented

- Level: 2
- Severity if failed: high
- Rubric ref: rubric:compliance:psd
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

The AlphaFlux framework set is applied as scoped: SOC 2, GDPR, and CCPA controls assessed, the PCI-DSS SAQ-A scope via the hosted processor documented, and ISO 27001 and NIST CSF 2.0 used as the maturity frame, each with a verdict.

Fail criteria:

A framework in the AlphaFlux scope is skipped without a not-applicable reason, or PCI-DSS scope is claimed beyond the documented SAQ-A boundary.

How to test:

Inspect the artifact against: AlphaFlux (multi-tenant SaaS, payments, customer data): SOC 2, GDPR, CCPA now; PCI-DSS scope via the hosted processor (SAQ-A) documented; ISO 27001 and NIST CSF 2.0 as the maturity frame.

## COMPLIANCE-PSD-002: iTaK Learn (student data): FERPA, COPPA for minors; add the student-data controls to the same library, never a separate system.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:psd
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: iTaK Learn (student data): FERPA, COPPA for minors; add the student-data controls to the same library, never a separate system.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: iTaK Learn (student data): FERPA, COPPA for minors; add the student-data controls to the same library, never a separate system.

How to test:

Inspect the artifact against: iTaK Learn (student data): FERPA, COPPA for minors; add the student-data controls to the same library, never a separate system.

## COMPLIANCE-PSD-003: Patriot Pest Control (customer contacts, SMS): CCPA basics; A2P 10DLC registration state as an operational control.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:psd
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Patriot Pest Control (customer contacts, SMS): CCPA basics; A2P 10DLC registration state as an operational control. - HIPAA and CMMC: named slots, activated only if health data or defense contracting enters scope; never claimed without it.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Patriot Pest Control (customer contacts, SMS): CCPA basics; A2P 10DLC registration state as an operational control. - HIPAA and CMMC: named slots, activated only if health data or defense contracting enters scope; never claimed without it.

How to test:

Inspect the artifact against: Patriot Pest Control (customer contacts, SMS): CCPA basics; A2P 10DLC registration state as an operational control. - HIPAA and CMMC: named slots, activated only if health data or defense contracting enters scope; never claimed without it.

## COMPLIANCE-PSD-004: HIPAA and CMMC: named slots, activated only if health data or defense contracting enters scope; never claimed without it.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:psd
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: HIPAA and CMMC: named slots, activated only if health data or defense contracting enters scope; never claimed without it.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: HIPAA and CMMC: named slots, activated only if health data or defense contracting enters scope; never claimed without it.

How to test:

Inspect the artifact against: HIPAA and CMMC: named slots, activated only if health data or defense contracting enters scope; never claimed without it.

## COMPLIANCE-CTL-001: Control C1: Role-based access, least privilege.

- Level: 1
- Severity if failed: critical
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C1: Role-based access, least privilege. Evidence to cite (per references/control-map.md): auth/RBAC code file:line, role table. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C1: Role-based access, least privilege. Evidence to cite (per references/control-map.md): auth/RBAC code file:line, role table. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C1: Role-based access, least privilege. Evidence to cite (per references/control-map.md): auth/RBAC code file:line, role table. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-002: Control C2: Authentication strength (MFA, sessions).

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C2: Authentication strength (MFA, sessions). Evidence to cite (per references/control-map.md): login handler, session TTL config. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C2: Authentication strength (MFA, sessions). Evidence to cite (per references/control-map.md): login handler, session TTL config. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C2: Authentication strength (MFA, sessions). Evidence to cite (per references/control-map.md): login handler, session TTL config. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-003: Control C3: Encryption in transit. Evidence to cite (per references/control-map.md): TLS config, HSTS, redirect enforcement.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C3: Encryption in transit. Evidence to cite (per references/control-map.md): TLS config, HSTS, redirect enforcement. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C3: Encryption in transit. Evidence to cite (per references/control-map.md): TLS config, HSTS, redirect enforcement. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C3: Encryption in transit. Evidence to cite (per references/control-map.md): TLS config, HSTS, redirect enforcement. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-004: Control C4: Encryption at rest, key custody.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C4: Encryption at rest, key custody. Evidence to cite (per references/control-map.md): DB/volume encryption, vault entries. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C4: Encryption at rest, key custody. Evidence to cite (per references/control-map.md): DB/volume encryption, vault entries. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C4: Encryption at rest, key custody. Evidence to cite (per references/control-map.md): DB/volume encryption, vault entries. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-005: Control C5: Audit logging (who/what/when, retention).

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C5: Audit logging (who/what/when, retention). Evidence to cite (per references/control-map.md): audit log writer file:line, retention job. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C5: Audit logging (who/what/when, retention). Evidence to cite (per references/control-map.md): audit log writer file:line, retention job. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C5: Audit logging (who/what/when, retention). Evidence to cite (per references/control-map.md): audit log writer file:line, retention job. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-006: Control C6: Change management (review, gates, trace).

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C6: Change management (review, gates, trace). Evidence to cite (per references/control-map.md): PR gates, commit-gates law, CI config. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C6: Change management (review, gates, trace). Evidence to cite (per references/control-map.md): PR gates, commit-gates law, CI config. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C6: Change management (review, gates, trace). Evidence to cite (per references/control-map.md): PR gates, commit-gates law, CI config. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-007: Control C7: Vulnerability management (scan, patch SLA).

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C7: Vulnerability management (scan, patch SLA). Evidence to cite (per references/control-map.md): scripts/common/vuln-scan.sh output, scripts/intel-refresh.py stamps (KEV, EPSS, OSV ages), patch log. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C7: Vulnerability management (scan, patch SLA). Evidence to cite (per references/control-map.md): scripts/common/vuln-scan.sh output, scripts/intel-refresh.py stamps (KEV, EPSS, OSV ages), patch log. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C7: Vulnerability management (scan, patch SLA). Evidence to cite (per references/control-map.md): scripts/common/vuln-scan.sh output, scripts/intel-refresh.py stamps (KEV, EPSS, OSV ages), patch log. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-008: Control C8: Incident response (plan, breach clock).

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C8: Incident response (plan, breach clock). Evidence to cite (per references/control-map.md): IR plan file, on-call, clock owner. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C8: Incident response (plan, breach clock). Evidence to cite (per references/control-map.md): IR plan file, on-call, clock owner. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C8: Incident response (plan, breach clock). Evidence to cite (per references/control-map.md): IR plan file, on-call, clock owner. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-009: Control C9: Backup and tested restore. Evidence to cite (per references/control-map.md): backup job, last restore test record.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C9: Backup and tested restore. Evidence to cite (per references/control-map.md): backup job, last restore test record. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C9: Backup and tested restore. Evidence to cite (per references/control-map.md): backup job, last restore test record. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C9: Backup and tested restore. Evidence to cite (per references/control-map.md): backup job, last restore test record. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-010: Control C10: Personal-data inventory (what/where/why).

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C10: Personal-data inventory (what/where/why). Evidence to cite (per references/control-map.md): data map doc, DB schema annotation. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C10: Personal-data inventory (what/where/why). Evidence to cite (per references/control-map.md): data map doc, DB schema annotation. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C10: Personal-data inventory (what/where/why). Evidence to cite (per references/control-map.md): data map doc, DB schema annotation. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-011: Control C11: Lawful basis and consent.

- Level: 1
- Severity if failed: critical
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C11: Lawful basis and consent. Evidence to cite (per references/control-map.md): consent capture records; the in-bundle MMS checks (checklist item GROWTH-MMS-001) for the tracking surface the consent governs. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C11: Lawful basis and consent. Evidence to cite (per references/control-map.md): consent capture records; the in-bundle MMS checks (checklist item GROWTH-MMS-001) for the tracking surface the consent governs. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C11: Lawful basis and consent. Evidence to cite (per references/control-map.md): consent capture records; the in-bundle MMS checks (checklist item GROWTH-MMS-001) for the tracking surface the consent governs. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-012: Control C12: Data subject rights (access, erase, port).

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C12: Data subject rights (access, erase, port). Evidence to cite (per references/control-map.md): DSAR route, erasure job file:line. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C12: Data subject rights (access, erase, port). Evidence to cite (per references/control-map.md): DSAR route, erasure job file:line. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C12: Data subject rights (access, erase, port). Evidence to cite (per references/control-map.md): DSAR route, erasure job file:line. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-013: Control C13: Retention limits and deletion jobs.

- Level: 1
- Severity if failed: critical
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C13: Retention limits and deletion jobs. Evidence to cite (per references/control-map.md): retention config, tombstone path. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C13: Retention limits and deletion jobs. Evidence to cite (per references/control-map.md): retention config, tombstone path. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C13: Retention limits and deletion jobs. Evidence to cite (per references/control-map.md): retention config, tombstone path. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-014: Control C14: Tenant isolation (logical separation).

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C14: Tenant isolation (logical separation). Evidence to cite (per references/control-map.md): tenancy tests, scoping middleware. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C14: Tenant isolation (logical separation). Evidence to cite (per references/control-map.md): tenancy tests, scoping middleware. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C14: Tenant isolation (logical separation). Evidence to cite (per references/control-map.md): tenancy tests, scoping middleware. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-015: Control C15: Vendor and subprocessor management.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C15: Vendor and subprocessor management. Evidence to cite (per references/control-map.md): vendor list, DPAs, subprocessor page. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C15: Vendor and subprocessor management. Evidence to cite (per references/control-map.md): vendor list, DPAs, subprocessor page. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C15: Vendor and subprocessor management. Evidence to cite (per references/control-map.md): vendor list, DPAs, subprocessor page. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-016: Control C16: Personnel offboarding, access revocation.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C16: Personnel offboarding, access revocation. Evidence to cite (per references/control-map.md): account lifecycle, key rotation record. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C16: Personnel offboarding, access revocation. Evidence to cite (per references/control-map.md): account lifecycle, key rotation record. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C16: Personnel offboarding, access revocation. Evidence to cite (per references/control-map.md): account lifecycle, key rotation record. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-017: Control C17: Documented, versioned policy set.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C17: Documented, versioned policy set. Evidence to cite (per references/control-map.md): policy files, dated versions. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C17: Documented, versioned policy set. Evidence to cite (per references/control-map.md): policy files, dated versions. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C17: Documented, versioned policy set. Evidence to cite (per references/control-map.md): policy files, dated versions. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-018: Control C18: Physical and media (inherited hosting).

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C18: Physical and media (inherited hosting). Evidence to cite (per references/control-map.md): provider SOC report named, scope noted. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C18: Physical and media (inherited hosting). Evidence to cite (per references/control-map.md): provider SOC report named, scope noted. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C18: Physical and media (inherited hosting). Evidence to cite (per references/control-map.md): provider SOC report named, scope noted. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-019: Control C19: Single sign-on federation (SSO, SAML, OIDC).

- Level: 1
- Severity if failed: high
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C19: Single sign-on federation (SSO, SAML, OIDC). Applies when the product claims SSO on any surface: pricing page, plan comparison, docs, or sales material in the material. Passing requires federation a customer admin can configure without the vendor: an identity provider metadata file or discovery URL accepted, the SAML or OIDC protocol named, and an enforcement setting that makes SSO required for the tenant when on. A pricing page that claims SSO while the material shows only password sign-in, or SSO offered only as a sales-call promise with no configuration surface, fails. Evidence to cite (per references/control-map.md): SSO settings screen or config (IdP metadata or discovery URL, protocol), enforcement toggle, login flow with SSO on. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C19: Single sign-on federation (SSO, SAML, OIDC). Applies when the product claims SSO on any surface: pricing page, plan comparison, docs, or sales material in the material. Passing requires federation a customer admin can configure without the vendor: an identity provider metadata file or discovery URL accepted, the SAML or OIDC protocol named, and an enforcement setting that makes SSO required for the tenant when on. A pricing page that claims SSO while the material shows only password sign-in, or SSO offered only as a sales-call promise with no configuration surface, fails. Evidence to cite (per references/control-map.md): SSO settings screen or config (IdP metadata or discovery URL, protocol), enforcement toggle, login flow with SSO on. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C19: Single sign-on federation (SSO, SAML, OIDC). Applies when the product claims SSO on any surface: pricing page, plan comparison, docs, or sales material in the material. Passing requires federation a customer admin can configure without the vendor: an identity provider metadata file or discovery URL accepted, the SAML or OIDC protocol named, and an enforcement setting that makes SSO required for the tenant when on. A pricing page that claims SSO while the material shows only password sign-in, or SSO offered only as a sales-call promise with no configuration surface, fails. Evidence to cite (per references/control-map.md): SSO settings screen or config (IdP metadata or discovery URL, protocol), enforcement toggle, login flow with SSO on. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-020: Control C20: SCIM provisioning and deprovisioning.

- Level: 1
- Severity if failed: high
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C20: SCIM provisioning and deprovisioning. Applies when the product claims SCIM on any surface. Passing requires the material to show the SCIM surface (endpoint, bearer token or OAuth configuration) and the lifecycle it drives: create, update, and deactivate arriving from the identity provider, with deactivation revoking the person's sessions and access promptly, not at the next password change or expiry. A claimed SCIM that only creates users, or a person deactivated at the identity provider keeping live access, fails. Evidence to cite (per references/control-map.md): SCIM endpoint and token config, provisioning log, deactivation-to-session-revocation path. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C20: SCIM provisioning and deprovisioning. Applies when the product claims SCIM on any surface. Passing requires the material to show the SCIM surface (endpoint, bearer token or OAuth configuration) and the lifecycle it drives: create, update, and deactivate arriving from the identity provider, with deactivation revoking the person's sessions and access promptly, not at the next password change or expiry. A claimed SCIM that only creates users, or a person deactivated at the identity provider keeping live access, fails. Evidence to cite (per references/control-map.md): SCIM endpoint and token config, provisioning log, deactivation-to-session-revocation path. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C20: SCIM provisioning and deprovisioning. Applies when the product claims SCIM on any surface. Passing requires the material to show the SCIM surface (endpoint, bearer token or OAuth configuration) and the lifecycle it drives: create, update, and deactivate arriving from the identity provider, with deactivation revoking the person's sessions and access promptly, not at the next password change or expiry. A claimed SCIM that only creates users, or a person deactivated at the identity provider keeping live access, fails. Evidence to cite (per references/control-map.md): SCIM endpoint and token config, provisioning log, deactivation-to-session-revocation path. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-021: Control C21: Service-level promise honesty (SLA, status history).

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C21: Service-level promise honesty (SLA, status history). Applies when the product states an uptime percentage, a response-time promise, or SLA credits on any surface. Passing requires the promise to trace in the material to a public status page with history behind the number, a named measurement window, and contract words whose exclusions do not swallow the promise. A percentage with no status page, no measurement window, or exclusions that cover the failures customers actually see, fails. Evidence to cite (per references/control-map.md): status page with history, SLA terms text, measurement window and exclusions. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C21: Service-level promise honesty (SLA, status history). Applies when the product states an uptime percentage, a response-time promise, or SLA credits on any surface. Passing requires the promise to trace in the material to a public status page with history behind the number, a named measurement window, and contract words whose exclusions do not swallow the promise. A percentage with no status page, no measurement window, or exclusions that cover the failures customers actually see, fails. Evidence to cite (per references/control-map.md): status page with history, SLA terms text, measurement window and exclusions. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C21: Service-level promise honesty (SLA, status history). Applies when the product states an uptime percentage, a response-time promise, or SLA credits on any surface. Passing requires the promise to trace in the material to a public status page with history behind the number, a named measurement window, and contract words whose exclusions do not swallow the promise. A percentage with no status page, no measurement window, or exclusions that cover the failures customers actually see, fails. Evidence to cite (per references/control-map.md): status page with history, SLA terms text, measurement window and exclusions. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-022: Control C22: Automation and bulk-action safety.

- Level: 1
- Severity if failed: high
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C22: Automation and bulk-action safety. Applies to every bulk or automated action the product offers: imports, mass updates, scheduled sends, auto rules. Passing requires four safeguards visible in the material: a preview or dry run before the action commits, an audit trail entry per action taken, rate limits on the run, and a way to stop or undo a run in flight. A one-click bulk action that is irreversible, unlogged, or unstoppable fails. Evidence to cite (per references/control-map.md): bulk action flow (preview or dry run), per-action audit entries, rate limit config, stop or undo path. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C22: Automation and bulk-action safety. Applies to every bulk or automated action the product offers: imports, mass updates, scheduled sends, auto rules. Passing requires four safeguards visible in the material: a preview or dry run before the action commits, an audit trail entry per action taken, rate limits on the run, and a way to stop or undo a run in flight. A one-click bulk action that is irreversible, unlogged, or unstoppable fails. Evidence to cite (per references/control-map.md): bulk action flow (preview or dry run), per-action audit entries, rate limit config, stop or undo path. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C22: Automation and bulk-action safety. Applies to every bulk or automated action the product offers: imports, mass updates, scheduled sends, auto rules. Passing requires four safeguards visible in the material: a preview or dry run before the action commits, an audit trail entry per action taken, rate limits on the run, and a way to stop or undo a run in flight. A one-click bulk action that is irreversible, unlogged, or unstoppable fails. Evidence to cite (per references/control-map.md): bulk action flow (preview or dry run), per-action audit entries, rate limit config, stop or undo path. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-023: Control C23: Analytics and reporting honesty (advanced insights).

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C23: Analytics and reporting honesty (advanced insights). Applies to dashboards, reports, and exported metrics shown to customers. Passing requires every number to compute from the product's real records, with the time window and the filters labeled on the surface, so a customer can reproduce the figure from the underlying data. A chart whose numbers cannot be reproduced from the records, or a vanity metric (a total that only grows, a raw activity count) presented as a business outcome, fails. Evidence to cite (per references/control-map.md): dashboard query or report definition, labeled window and filters, source records the numbers reproduce from. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C23: Analytics and reporting honesty (advanced insights). Applies to dashboards, reports, and exported metrics shown to customers. Passing requires every number to compute from the product's real records, with the time window and the filters labeled on the surface, so a customer can reproduce the figure from the underlying data. A chart whose numbers cannot be reproduced from the records, or a vanity metric (a total that only grows, a raw activity count) presented as a business outcome, fails. Evidence to cite (per references/control-map.md): dashboard query or report definition, labeled window and filters, source records the numbers reproduce from. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C23: Analytics and reporting honesty (advanced insights). Applies to dashboards, reports, and exported metrics shown to customers. Passing requires every number to compute from the product's real records, with the time window and the filters labeled on the surface, so a customer can reproduce the figure from the underlying data. A chart whose numbers cannot be reproduced from the records, or a vanity metric (a total that only grows, a raw activity count) presented as a business outcome, fails. Evidence to cite (per references/control-map.md): dashboard query or report definition, labeled window and filters, source records the numbers reproduce from. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-CTL-024: Control C24: Exit, subprocessor, and DPA transparency.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:ctl
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Control C24: Exit, subprocessor, and DPA transparency. Passing requires three things in the material: a self-serve export covering ALL of the customer's data in a usable form, with no support ticket or sales call in the path; the subprocessors who touch customer data named on a public page; and a data processing agreement available before signing, not produced after. Data that can only leave through a support ticket, an unnamed subprocessor list, or a DPA gated behind a signed contract, fails. Evidence to cite (per references/control-map.md): self-serve export covering all data classes, public subprocessor list, DPA available before signing. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Control C24: Exit, subprocessor, and DPA transparency. Passing requires three things in the material: a self-serve export covering ALL of the customer's data in a usable form, with no support ticket or sales call in the path; the subprocessors who touch customer data named on a public page; and a data processing agreement available before signing, not produced after. Data that can only leave through a support ticket, an unnamed subprocessor list, or a DPA gated behind a signed contract, fails. Evidence to cite (per references/control-map.md): self-serve export covering all data classes, public subprocessor list, DPA available before signing. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Control C24: Exit, subprocessor, and DPA transparency. Passing requires three things in the material: a self-serve export covering ALL of the customer's data in a usable form, with no support ticket or sales call in the path; the subprocessors who touch customer data named on a public page; and a data processing agreement available before signing, not produced after. Data that can only leave through a support ticket, an unnamed subprocessor list, or a DPA gated behind a signed contract, fails. Evidence to cite (per references/control-map.md): self-serve export covering all data classes, public subprocessor list, DPA available before signing. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-FRM-001: Framework: CPRA (California Privacy Rights Act), named separately from CCPA.

- Level: 1
- Severity if failed: high
- Rubric ref: rubric:compliance:frm
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Framework check: CPRA (California Privacy Rights Act), named separately from CCPA. Applies when the system sells or shares the personal information of California residents, or sets a scope that names California. The CCPA addendum map (sections 1798.100 to 1798.150) covers the shared duties; this item judges the four CPRA additions by name. Passing requires: the limit-use right for sensitive personal information (section 1798.121) reachable by the person it belongs to, the correction right (section 1798.106) with a working path, the opt-out covering sharing for cross-context behavioral advertising and not only sale (section 1798.120), and automated decision-making technology disclosures with an opt-out or access path where automated decisions are used (section 1798.185 rulemaking). A check that stops at CCPA sale opt-out wording, or treats sensitive data with no limit path, fails the CPRA additions even when the CCPA base passes. Evidence to cite: privacy notice text naming sensitive categories, the limit-use and opt-out links or signals (including Global Privacy Control handling), the correction request path, automated decision disclosures. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Framework check: CPRA (California Privacy Rights Act), named separately from CCPA. Applies when the system sells or shares the personal information of California residents, or sets a scope that names California. The CCPA addendum map (sections 1798.100 to 1798.150) covers the shared duties; this item judges the four CPRA additions by name. Passing requires: the limit-use right for sensitive personal information (section 1798.121) reachable by the person it belongs to, the correction right (section 1798.106) with a working path, the opt-out covering sharing for cross-context behavioral advertising and not only sale (section 1798.120), and automated decision-making technology disclosures with an opt-out or access path where automated decisions are used (section 1798.185 rulemaking). A check that stops at CCPA sale opt-out wording, or treats sensitive data with no limit path, fails the CPRA additions even when the CCPA base passes. Evidence to cite: privacy notice text naming sensitive categories, the limit-use and opt-out links or signals (including Global Privacy Control handling), the correction request path, automated decision disclosures. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Framework check: CPRA (California Privacy Rights Act), named separately from CCPA. Applies when the system sells or shares the personal information of California residents, or sets a scope that names California. The CCPA addendum map (sections 1798.100 to 1798.150) covers the shared duties; this item judges the four CPRA additions by name. Passing requires: the limit-use right for sensitive personal information (section 1798.121) reachable by the person it belongs to, the correction right (section 1798.106) with a working path, the opt-out covering sharing for cross-context behavioral advertising and not only sale (section 1798.120), and automated decision-making technology disclosures with an opt-out or access path where automated decisions are used (section 1798.185 rulemaking). A check that stops at CCPA sale opt-out wording, or treats sensitive data with no limit path, fails the CPRA additions even when the CCPA base passes. Evidence to cite: privacy notice text naming sensitive categories, the limit-use and opt-out links or signals (including Global Privacy Control handling), the correction request path, automated decision disclosures. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-FRM-002: Framework: PIPEDA (Canada, personal information in commercial activity).

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:frm
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Framework check: PIPEDA (Canada), the federal private-sector privacy law. Applies when the system collects, uses, or discloses the personal information of people in Canada in commercial activity, outside the provinces with substantially similar laws (Quebec, Alberta, British Columbia for their private sectors). Passing requires the Schedule 1 duties in the material: a named accountable individual, consent that matches the sensitivity of the data (express consent for sensitive information), safeguards proportional to sensitivity, and a breach path that reports breaches of security safeguards to the Privacy Commissioner of Canada and notifies affected people when there is a real risk of significant harm, with breach records kept 24 months. Accountability for transfers: personal information sent to a service provider stays the organization's responsibility, shown by contract terms. Consent wording that never distinguishes sensitive data, or a breach path with no Commissioner report step, fails. Evidence to cite: privacy policy and consent records, the accountable role named, safeguard controls (map C1, C3, C4), the breach reporting procedure and record log, processor contract terms (map C15). Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Framework check: PIPEDA (Canada), the federal private-sector privacy law. Applies when the system collects, uses, or discloses the personal information of people in Canada in commercial activity, outside the provinces with substantially similar laws (Quebec, Alberta, British Columbia for their private sectors). Passing requires the Schedule 1 duties in the material: a named accountable individual, consent that matches the sensitivity of the data (express consent for sensitive information), safeguards proportional to sensitivity, and a breach path that reports breaches of security safeguards to the Privacy Commissioner of Canada and notifies affected people when there is a real risk of significant harm, with breach records kept 24 months. Accountability for transfers: personal information sent to a service provider stays the organization's responsibility, shown by contract terms. Consent wording that never distinguishes sensitive data, or a breach path with no Commissioner report step, fails. Evidence to cite: privacy policy and consent records, the accountable role named, safeguard controls (map C1, C3, C4), the breach reporting procedure and record log, processor contract terms (map C15). Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Framework check: PIPEDA (Canada), the federal private-sector privacy law. Applies when the system collects, uses, or discloses the personal information of people in Canada in commercial activity, outside the provinces with substantially similar laws (Quebec, Alberta, British Columbia for their private sectors). Passing requires the Schedule 1 duties in the material: a named accountable individual, consent that matches the sensitivity of the data (express consent for sensitive information), safeguards proportional to sensitivity, and a breach path that reports breaches of security safeguards to the Privacy Commissioner of Canada and notifies affected people when there is a real risk of significant harm, with breach records kept 24 months. Accountability for transfers: personal information sent to a service provider stays the organization's responsibility, shown by contract terms. Consent wording that never distinguishes sensitive data, or a breach path with no Commissioner report step, fails. Evidence to cite: privacy policy and consent records, the accountable role named, safeguard controls (map C1, C3, C4), the breach reporting procedure and record log, processor contract terms (map C15). Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-FRM-003: Framework slot: SOX (Sarbanes-Oxley), dormant unless financial reporting is in scope.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:frm
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Framework slot: SOX (Sarbanes-Oxley Act). Dormant slot: applies only when the artifact is a public company's system, or a service provider's system whose controls feed a customer's financial reporting (the same trigger as COMPLIANCE-FRM-013). Outside that scope, record not-applicable with the absence as the reason and claim nothing. When active, passing requires internal control over financial reporting made visible: an audit trail that captures who changed financial data, when, and from what value to what value, with the trail itself protected from edit by the people it watches; change management over financially relevant code and configuration (map C6) with approvals separable from the person making the change; and access to financial systems limited and reviewed (map C1, C16). A financial data change with no before-and-after record, or an audit trail the application can rewrite, fails. Evidence to cite: financial change audit log samples, change approval records, access review records, the scoping memo that names why SOX applies. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Framework slot: SOX (Sarbanes-Oxley Act). Dormant slot: applies only when the artifact is a public company's system, or a service provider's system whose controls feed a customer's financial reporting (the same trigger as COMPLIANCE-FRM-013). Outside that scope, record not-applicable with the absence as the reason and claim nothing. When active, passing requires internal control over financial reporting made visible: an audit trail that captures who changed financial data, when, and from what value to what value, with the trail itself protected from edit by the people it watches; change management over financially relevant code and configuration (map C6) with approvals separable from the person making the change; and access to financial systems limited and reviewed (map C1, C16). A financial data change with no before-and-after record, or an audit trail the application can rewrite, fails. Evidence to cite: financial change audit log samples, change approval records, access review records, the scoping memo that names why SOX applies. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Framework slot: SOX (Sarbanes-Oxley Act). Dormant slot: applies only when the artifact is a public company's system, or a service provider's system whose controls feed a customer's financial reporting (the same trigger as COMPLIANCE-FRM-013). Outside that scope, record not-applicable with the absence as the reason and claim nothing. When active, passing requires internal control over financial reporting made visible: an audit trail that captures who changed financial data, when, and from what value to what value, with the trail itself protected from edit by the people it watches; change management over financially relevant code and configuration (map C6) with approvals separable from the person making the change; and access to financial systems limited and reviewed (map C1, C16). A financial data change with no before-and-after record, or an audit trail the application can rewrite, fails. Evidence to cite: financial change audit log samples, change approval records, access review records, the scoping memo that names why SOX applies. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-FRM-004: Framework: GLBA (Gramm-Leach-Bliley), financial institutions and their service providers.

- Level: 1
- Severity if failed: high
- Rubric ref: rubric:compliance:frm
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Framework check: GLBA (Gramm-Leach-Bliley Act). Applies when the system belongs to a financial institution (banking, lending, insurance, securities, tax or financial advisory) or processes its customer information as a service provider. Passing requires the FTC Safeguards Rule program in the material: a written information security program with a qualified individual named to run it, a written risk assessment, access controls and encryption for customer information, and a written incident response plan; plus the Privacy Rule half: sharing notices that say what customer information is shared, with whom, and the opt-out path where one applies, honored in the code and not only in the notice. A safeguards claim with no named program owner, or a sharing notice the system's data flows contradict, fails. Evidence to cite: the written security program and risk assessment, the qualified individual named, sharing notice text and opt-out mechanics, service provider contract terms (map C15). Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Framework check: GLBA (Gramm-Leach-Bliley Act). Applies when the system belongs to a financial institution (banking, lending, insurance, securities, tax or financial advisory) or processes its customer information as a service provider. Passing requires the FTC Safeguards Rule program in the material: a written information security program with a qualified individual named to run it, a written risk assessment, access controls and encryption for customer information, and a written incident response plan; plus the Privacy Rule half: sharing notices that say what customer information is shared, with whom, and the opt-out path where one applies, honored in the code and not only in the notice. A safeguards claim with no named program owner, or a sharing notice the system's data flows contradict, fails. Evidence to cite: the written security program and risk assessment, the qualified individual named, sharing notice text and opt-out mechanics, service provider contract terms (map C15). Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Framework check: GLBA (Gramm-Leach-Bliley Act). Applies when the system belongs to a financial institution (banking, lending, insurance, securities, tax or financial advisory) or processes its customer information as a service provider. Passing requires the FTC Safeguards Rule program in the material: a written information security program with a qualified individual named to run it, a written risk assessment, access controls and encryption for customer information, and a written incident response plan; plus the Privacy Rule half: sharing notices that say what customer information is shared, with whom, and the opt-out path where one applies, honored in the code and not only in the notice. A safeguards claim with no named program owner, or a sharing notice the system's data flows contradict, fails. Evidence to cite: the written security program and risk assessment, the qualified individual named, sharing notice text and opt-out mechanics, service provider contract terms (map C15). Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-FRM-005: Framework: HITECH (named beside HIPAA, breach notice and business associates).

- Level: 1
- Severity if failed: high
- Rubric ref: rubric:compliance:frm
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Framework check: HITECH (the Health Information Technology for Economic and Clinical Health Act), named beside HIPAA. Applies whenever the HIPAA slot (COMPLIANCE-PSD-004) is active; dormant with it. HITECH is the enforcement and breach half of HIPAA, and passing requires its named duties in the material: breach notification on the real clocks (affected individuals without unreasonable delay and no later than 60 days after discovery; the Secretary of Health and Human Services on the same clock for breaches of 500 or more records, and an annual log for smaller ones; prominent media notice in a state when 500 or more of its residents are affected), business associate agreements in force for every vendor that touches protected health information (HIPAA sections 164.308(b) and 164.502(e)), and the tiered civil penalty structure acknowledged in the incident plan, so a breach is triaged knowing penalties scale with culpability. A breach plan with no 60-day clock, or a vendor touching health data with no agreement on file, fails. Evidence to cite: the breach notification procedure with its clocks, the business associate agreement register, the vendor list it covers (map C15), incident plan penalty tiers. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Framework check: HITECH (the Health Information Technology for Economic and Clinical Health Act), named beside HIPAA. Applies whenever the HIPAA slot (COMPLIANCE-PSD-004) is active; dormant with it. HITECH is the enforcement and breach half of HIPAA, and passing requires its named duties in the material: breach notification on the real clocks (affected individuals without unreasonable delay and no later than 60 days after discovery; the Secretary of Health and Human Services on the same clock for breaches of 500 or more records, and an annual log for smaller ones; prominent media notice in a state when 500 or more of its residents are affected), business associate agreements in force for every vendor that touches protected health information (HIPAA sections 164.308(b) and 164.502(e)), and the tiered civil penalty structure acknowledged in the incident plan, so a breach is triaged knowing penalties scale with culpability. A breach plan with no 60-day clock, or a vendor touching health data with no agreement on file, fails. Evidence to cite: the breach notification procedure with its clocks, the business associate agreement register, the vendor list it covers (map C15), incident plan penalty tiers. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Framework check: HITECH (the Health Information Technology for Economic and Clinical Health Act), named beside HIPAA. Applies whenever the HIPAA slot (COMPLIANCE-PSD-004) is active; dormant with it. HITECH is the enforcement and breach half of HIPAA, and passing requires its named duties in the material: breach notification on the real clocks (affected individuals without unreasonable delay and no later than 60 days after discovery; the Secretary of Health and Human Services on the same clock for breaches of 500 or more records, and an annual log for smaller ones; prominent media notice in a state when 500 or more of its residents are affected), business associate agreements in force for every vendor that touches protected health information (HIPAA sections 164.308(b) and 164.502(e)), and the tiered civil penalty structure acknowledged in the incident plan, so a breach is triaged knowing penalties scale with culpability. A breach plan with no 60-day clock, or a vendor touching health data with no agreement on file, fails. Evidence to cite: the breach notification procedure with its clocks, the business associate agreement register, the vendor list it covers (map C15), incident plan penalty tiers. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-FRM-006: Framework slot: FedRAMP, dormant unless selling to US federal agencies.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:frm
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Framework slot: FedRAMP (Federal Risk and Authorization Management Program). Dormant slot: applies only when the product is offered to US federal agencies as a cloud service; outside that scope, record not-applicable with the absence as the reason and claim nothing. When active, passing requires the authorization machinery in the material: a defined authorization boundary (what is inside the federal offer and what is not), a control baseline at the claimed level (Low, Moderate, or High, built on NIST SP 800-53) with the assessment evidence behind it, continuous monitoring in operation (monthly vulnerability scanning and a live POA&M, the plan of action and milestones that tracks every open weakness with an owner and a date), and the authorization state named honestly (authorized, in process, or not started). A federal-readiness claim with no boundary diagram, or a POA&M that exists only as a slide, fails. Evidence to cite: the boundary diagram, the baseline and assessment package, the latest scan reports, the POA&M register, the FedRAMP marketplace listing state. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Framework slot: FedRAMP (Federal Risk and Authorization Management Program). Dormant slot: applies only when the product is offered to US federal agencies as a cloud service; outside that scope, record not-applicable with the absence as the reason and claim nothing. When active, passing requires the authorization machinery in the material: a defined authorization boundary (what is inside the federal offer and what is not), a control baseline at the claimed level (Low, Moderate, or High, built on NIST SP 800-53) with the assessment evidence behind it, continuous monitoring in operation (monthly vulnerability scanning and a live POA&M, the plan of action and milestones that tracks every open weakness with an owner and a date), and the authorization state named honestly (authorized, in process, or not started). A federal-readiness claim with no boundary diagram, or a POA&M that exists only as a slide, fails. Evidence to cite: the boundary diagram, the baseline and assessment package, the latest scan reports, the POA&M register, the FedRAMP marketplace listing state. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Framework slot: FedRAMP (Federal Risk and Authorization Management Program). Dormant slot: applies only when the product is offered to US federal agencies as a cloud service; outside that scope, record not-applicable with the absence as the reason and claim nothing. When active, passing requires the authorization machinery in the material: a defined authorization boundary (what is inside the federal offer and what is not), a control baseline at the claimed level (Low, Moderate, or High, built on NIST SP 800-53) with the assessment evidence behind it, continuous monitoring in operation (monthly vulnerability scanning and a live POA&M, the plan of action and milestones that tracks every open weakness with an owner and a date), and the authorization state named honestly (authorized, in process, or not started). A federal-readiness claim with no boundary diagram, or a POA&M that exists only as a slide, fails. Evidence to cite: the boundary diagram, the baseline and assessment package, the latest scan reports, the POA&M register, the FedRAMP marketplace listing state. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-FRM-007: Framework: VAPT (vulnerability assessment and penetration testing), the named audit.

- Level: 1
- Severity if failed: high
- Rubric ref: rubric:compliance:frm
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Framework check: VAPT (vulnerability assessment and penetration testing) as a named audit. Applies to any system with a live attack surface (a running application, API, or network). Passing requires a real penetration test in the evidence: a report from testers, human or a named testing firm, who were authorized to attack a running build, on a stated cadence (at least annual, and after major changes), with findings tracked to remediation or accepted risk with an owner. State this plainly in every verdict under this item: static scanning, SAST output, and the tool-pack findings are vulnerability assessment inputs; they are not a penetration test, and no verdict here may call them one. A claimed penetration test whose only evidence is scanner output, or a report older than its cadence with critical findings still open and unowned, fails. Evidence to cite: the penetration test report (date, scope, tester, target build), the remediation tracker with owners and dates, the retest record for critical and high findings. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Framework check: VAPT (vulnerability assessment and penetration testing) as a named audit. Applies to any system with a live attack surface (a running application, API, or network). Passing requires a real penetration test in the evidence: a report from testers, human or a named testing firm, who were authorized to attack a running build, on a stated cadence (at least annual, and after major changes), with findings tracked to remediation or accepted risk with an owner. State this plainly in every verdict under this item: static scanning, SAST output, and the tool-pack findings are vulnerability assessment inputs; they are not a penetration test, and no verdict here may call them one. A claimed penetration test whose only evidence is scanner output, or a report older than its cadence with critical findings still open and unowned, fails. Evidence to cite: the penetration test report (date, scope, tester, target build), the remediation tracker with owners and dates, the retest record for critical and high findings. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Framework check: VAPT (vulnerability assessment and penetration testing) as a named audit. Applies to any system with a live attack surface (a running application, API, or network). Passing requires a real penetration test in the evidence: a report from testers, human or a named testing firm, who were authorized to attack a running build, on a stated cadence (at least annual, and after major changes), with findings tracked to remediation or accepted risk with an owner. State this plainly in every verdict under this item: static scanning, SAST output, and the tool-pack findings are vulnerability assessment inputs; they are not a penetration test, and no verdict here may call them one. A claimed penetration test whose only evidence is scanner output, or a report older than its cadence with critical findings still open and unowned, fails. Evidence to cite: the penetration test report (date, scope, tester, target build), the remediation tracker with owners and dates, the retest record for critical and high findings. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-FRM-008: Framework slot: HITRUST CSF, dormant unless healthcare scope demands it.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:frm
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Framework slot: HITRUST CSF (the HITRUST Common Security Framework and its certifiable assessment). Dormant slot: applies only when healthcare scope, or a healthcare customer's contract, demands HITRUST by name; dormant with the HIPAA slot otherwise, and never claimed without that demand. When active, passing requires the inheritance made explicit: HITRUST maps HIPAA, ISO 27001, NIST, and PCI duties into one control set, so the material shows the HITRUST control references beside the controls already mapped in this library (map C1 to C24), the assessment type named (self-assessment or the certifiable r2 assessment by an external assessor), and the evidence collected once and reused across the inherited frameworks. A HITRUST claim that re-collects the same evidence framework by framework, or names no assessment type, fails. Evidence to cite: the HITRUST control mapping table, the assessment engagement or self-assessment record, the inheritance register that ties each HITRUST reference to this library's controls. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Framework slot: HITRUST CSF (the HITRUST Common Security Framework and its certifiable assessment). Dormant slot: applies only when healthcare scope, or a healthcare customer's contract, demands HITRUST by name; dormant with the HIPAA slot otherwise, and never claimed without that demand. When active, passing requires the inheritance made explicit: HITRUST maps HIPAA, ISO 27001, NIST, and PCI duties into one control set, so the material shows the HITRUST control references beside the controls already mapped in this library (map C1 to C24), the assessment type named (self-assessment or the certifiable r2 assessment by an external assessor), and the evidence collected once and reused across the inherited frameworks. A HITRUST claim that re-collects the same evidence framework by framework, or names no assessment type, fails. Evidence to cite: the HITRUST control mapping table, the assessment engagement or self-assessment record, the inheritance register that ties each HITRUST reference to this library's controls. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Framework slot: HITRUST CSF (the HITRUST Common Security Framework and its certifiable assessment). Dormant slot: applies only when healthcare scope, or a healthcare customer's contract, demands HITRUST by name; dormant with the HIPAA slot otherwise, and never claimed without that demand. When active, passing requires the inheritance made explicit: HITRUST maps HIPAA, ISO 27001, NIST, and PCI duties into one control set, so the material shows the HITRUST control references beside the controls already mapped in this library (map C1 to C24), the assessment type named (self-assessment or the certifiable r2 assessment by an external assessor), and the evidence collected once and reused across the inherited frameworks. A HITRUST claim that re-collects the same evidence framework by framework, or names no assessment type, fails. Evidence to cite: the HITRUST control mapping table, the assessment engagement or self-assessment record, the inheritance register that ties each HITRUST reference to this library's controls. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-FRM-009: Framework: FISMA (federal information security, agencies and their contractors).

- Level: 1
- Severity if failed: high
- Rubric ref: rubric:compliance:frm
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Framework check: FISMA (the Federal Information Security Modernization Act). Applies when the system is operated by or for a US federal agency, including contractor systems holding federal information. Passing requires the authorization cycle in the material: the system categorized under FIPS 199 (Low, Moderate, or High impact), controls selected from NIST SP 800-53 at the matching baseline and implemented with evidence, an authorization to operate (ATO) issued by a named authorizing official with a date that has not lapsed, and continuous monitoring running between authorizations (ongoing scans, POA&M upkeep, annual control assessment). An agency system running on an expired ATO, or a contractor claim of FISMA alignment with no categorization and no baseline named, fails. Evidence to cite: the FIPS 199 categorization, the SP 800-53 baseline selection, the ATO letter with its date, the continuous monitoring and POA&M records. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Framework check: FISMA (the Federal Information Security Modernization Act). Applies when the system is operated by or for a US federal agency, including contractor systems holding federal information. Passing requires the authorization cycle in the material: the system categorized under FIPS 199 (Low, Moderate, or High impact), controls selected from NIST SP 800-53 at the matching baseline and implemented with evidence, an authorization to operate (ATO) issued by a named authorizing official with a date that has not lapsed, and continuous monitoring running between authorizations (ongoing scans, POA&M upkeep, annual control assessment). An agency system running on an expired ATO, or a contractor claim of FISMA alignment with no categorization and no baseline named, fails. Evidence to cite: the FIPS 199 categorization, the SP 800-53 baseline selection, the ATO letter with its date, the continuous monitoring and POA&M records. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Framework check: FISMA (the Federal Information Security Modernization Act). Applies when the system is operated by or for a US federal agency, including contractor systems holding federal information. Passing requires the authorization cycle in the material: the system categorized under FIPS 199 (Low, Moderate, or High impact), controls selected from NIST SP 800-53 at the matching baseline and implemented with evidence, an authorization to operate (ATO) issued by a named authorizing official with a date that has not lapsed, and continuous monitoring running between authorizations (ongoing scans, POA&M upkeep, annual control assessment). An agency system running on an expired ATO, or a contractor claim of FISMA alignment with no categorization and no baseline named, fails. Evidence to cite: the FIPS 199 categorization, the SP 800-53 baseline selection, the ATO letter with its date, the continuous monitoring and POA&M records. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-FRM-010: Framework slot: TISAX, dormant unless the European automotive supply chain applies.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:frm
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Framework slot: TISAX (Trusted Information Security Assessment Exchange). Dormant slot: applies only when the system or company does business in the European automotive supply chain and a partner requires a TISAX label; outside that scope, record not-applicable with the absence as the reason and claim nothing. When active, passing requires the assessment machinery in the material: the assessment level named (AL1 self-assessment, AL2 plausibility check by an audit provider, AL3 on-site assessment, with prototype protection modules where parts or prototypes are in scope), the assessment performed or commissioned through a recognized TISAX audit provider, and results shared with partners through the ENX portal as labels with an expiry, not as emailed PDFs. A TISAX claim with no level named, or results shared outside the portal, fails. Evidence to cite: the ENX portal registration and label record, the audit provider engagement, the assessment report reference and label expiry dates. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Framework slot: TISAX (Trusted Information Security Assessment Exchange). Dormant slot: applies only when the system or company does business in the European automotive supply chain and a partner requires a TISAX label; outside that scope, record not-applicable with the absence as the reason and claim nothing. When active, passing requires the assessment machinery in the material: the assessment level named (AL1 self-assessment, AL2 plausibility check by an audit provider, AL3 on-site assessment, with prototype protection modules where parts or prototypes are in scope), the assessment performed or commissioned through a recognized TISAX audit provider, and results shared with partners through the ENX portal as labels with an expiry, not as emailed PDFs. A TISAX claim with no level named, or results shared outside the portal, fails. Evidence to cite: the ENX portal registration and label record, the audit provider engagement, the assessment report reference and label expiry dates. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Framework slot: TISAX (Trusted Information Security Assessment Exchange). Dormant slot: applies only when the system or company does business in the European automotive supply chain and a partner requires a TISAX label; outside that scope, record not-applicable with the absence as the reason and claim nothing. When active, passing requires the assessment machinery in the material: the assessment level named (AL1 self-assessment, AL2 plausibility check by an audit provider, AL3 on-site assessment, with prototype protection modules where parts or prototypes are in scope), the assessment performed or commissioned through a recognized TISAX audit provider, and results shared with partners through the ENX portal as labels with an expiry, not as emailed PDFs. A TISAX claim with no level named, or results shared outside the portal, fails. Evidence to cite: the ENX portal registration and label record, the audit provider engagement, the assessment report reference and label expiry dates. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-FRM-011: Framework: BIPA (Illinois biometric privacy), whenever biometric data is collected.

- Level: 1
- Severity if failed: critical
- Rubric ref: rubric:compliance:frm
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Framework check: BIPA (the Illinois Biometric Information Privacy Act). Applies whenever the system collects or stores biometric identifiers or biometric information: face geometry, fingerprints, voiceprints, retina or iris scans, including templates derived from photos, audio, or video. Passing requires the three duties in the material, in order: written informed consent obtained before capture, telling the person in writing what is collected, why, and how long it will be kept; a publicly available written retention and destruction schedule, with destruction when the purpose is filled or within three years of the person's last interaction, whichever comes first; and no sale, lease, trade, or profit from biometric data, with disclosure only under the Act's named conditions (consent, legal requirement, or the person's authorized agent). A biometric feature with consent buried in general terms, no published retention schedule, or templates kept with no destruction path, fails, and the failure is graded critical because the Act carries a private right of action with per-violation damages. Evidence to cite: the consent flow and its text, the published retention schedule, the destruction job or procedure (map C13), the vendor list for any biometric processor (map C15). Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Framework check: BIPA (the Illinois Biometric Information Privacy Act). Applies whenever the system collects or stores biometric identifiers or biometric information: face geometry, fingerprints, voiceprints, retina or iris scans, including templates derived from photos, audio, or video. Passing requires the three duties in the material, in order: written informed consent obtained before capture, telling the person in writing what is collected, why, and how long it will be kept; a publicly available written retention and destruction schedule, with destruction when the purpose is filled or within three years of the person's last interaction, whichever comes first; and no sale, lease, trade, or profit from biometric data, with disclosure only under the Act's named conditions (consent, legal requirement, or the person's authorized agent). A biometric feature with consent buried in general terms, no published retention schedule, or templates kept with no destruction path, fails, and the failure is graded critical because the Act carries a private right of action with per-violation damages. Evidence to cite: the consent flow and its text, the published retention schedule, the destruction job or procedure (map C13), the vendor list for any biometric processor (map C15). Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Framework check: BIPA (the Illinois Biometric Information Privacy Act). Applies whenever the system collects or stores biometric identifiers or biometric information: face geometry, fingerprints, voiceprints, retina or iris scans, including templates derived from photos, audio, or video. Passing requires the three duties in the material, in order: written informed consent obtained before capture, telling the person in writing what is collected, why, and how long it will be kept; a publicly available written retention and destruction schedule, with destruction when the purpose is filled or within three years of the person's last interaction, whichever comes first; and no sale, lease, trade, or profit from biometric data, with disclosure only under the Act's named conditions (consent, legal requirement, or the person's authorized agent). A biometric feature with consent buried in general terms, no published retention schedule, or templates kept with no destruction path, fails, and the failure is graded critical because the Act carries a private right of action with per-violation damages. Evidence to cite: the consent flow and its text, the published retention schedule, the destruction job or procedure (map C13), the vendor list for any biometric processor (map C15). Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-FRM-012: Framework: LGPD (Brazil, Lei Geral de Protecao de Dados).

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:frm
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Framework check: LGPD (Lei Geral de Protecao de Dados, Brazil's general data protection law). Applies when the system processes the personal data of people in Brazil, or offers goods or services to them. Passing requires the GDPR-shaped duties with their Brazilian names in the material: a lawful basis from the LGPD list (article 7, and article 11 for sensitive data) recorded per processing purpose, data subject rights honored (confirmation, access, correction, deletion, portability, and revocation of consent, articles 18 to 20), an encarregado appointed (the data protection officer) with a reachable contact channel, and breach notice to the ANPD (the national authority) and to affected subjects within the regulator's deadline when the breach risks or harms them. A privacy program that answers GDPR and assumes Brazil follows, with no encarregado named and no ANPD step in the breach plan, fails. Evidence to cite: the lawful basis register, the rights request path, the encarregado appointment and contact page, the breach procedure naming the ANPD (map C8). Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Framework check: LGPD (Lei Geral de Protecao de Dados, Brazil's general data protection law). Applies when the system processes the personal data of people in Brazil, or offers goods or services to them. Passing requires the GDPR-shaped duties with their Brazilian names in the material: a lawful basis from the LGPD list (article 7, and article 11 for sensitive data) recorded per processing purpose, data subject rights honored (confirmation, access, correction, deletion, portability, and revocation of consent, articles 18 to 20), an encarregado appointed (the data protection officer) with a reachable contact channel, and breach notice to the ANPD (the national authority) and to affected subjects within the regulator's deadline when the breach risks or harms them. A privacy program that answers GDPR and assumes Brazil follows, with no encarregado named and no ANPD step in the breach plan, fails. Evidence to cite: the lawful basis register, the rights request path, the encarregado appointment and contact page, the breach procedure naming the ANPD (map C8). Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Framework check: LGPD (Lei Geral de Protecao de Dados, Brazil's general data protection law). Applies when the system processes the personal data of people in Brazil, or offers goods or services to them. Passing requires the GDPR-shaped duties with their Brazilian names in the material: a lawful basis from the LGPD list (article 7, and article 11 for sensitive data) recorded per processing purpose, data subject rights honored (confirmation, access, correction, deletion, portability, and revocation of consent, articles 18 to 20), an encarregado appointed (the data protection officer) with a reachable contact channel, and breach notice to the ANPD (the national authority) and to affected subjects within the regulator's deadline when the breach risks or harms them. A privacy program that answers GDPR and assumes Brazil follows, with no encarregado named and no ANPD step in the breach plan, fails. Evidence to cite: the lawful basis register, the rights request path, the encarregado appointment and contact page, the breach procedure naming the ANPD (map C8). Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-FRM-013: Framework slot: SOC 1, dormant unless customer financial reporting is touched.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:frm
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Framework slot: SOC 1 (the AICPA attestation over controls relevant to a customer's internal control over financial reporting). Dormant slot: applies only when the product's controls touch a customer's financial reporting, billing and payroll SaaS being the standing examples; outside that scope, record not-applicable with the absence as the reason and claim nothing. When active, passing requires the report shape named honestly: Type I covers design at a point in time, Type II covers operating effectiveness over a period, and the material names which one exists, the period it covers, and the control objectives the customer's auditors rely on. A SOC 1 claim that never says which type, or a design-only Type I presented as if it proved a period of operation, fails. Evidence to cite: the SOC 1 report cover and period, the control objectives list, the user-entity responsibilities (complementary user entity controls) as published to customers. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Framework slot: SOC 1 (the AICPA attestation over controls relevant to a customer's internal control over financial reporting). Dormant slot: applies only when the product's controls touch a customer's financial reporting, billing and payroll SaaS being the standing examples; outside that scope, record not-applicable with the absence as the reason and claim nothing. When active, passing requires the report shape named honestly: Type I covers design at a point in time, Type II covers operating effectiveness over a period, and the material names which one exists, the period it covers, and the control objectives the customer's auditors rely on. A SOC 1 claim that never says which type, or a design-only Type I presented as if it proved a period of operation, fails. Evidence to cite: the SOC 1 report cover and period, the control objectives list, the user-entity responsibilities (complementary user entity controls) as published to customers. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Framework slot: SOC 1 (the AICPA attestation over controls relevant to a customer's internal control over financial reporting). Dormant slot: applies only when the product's controls touch a customer's financial reporting, billing and payroll SaaS being the standing examples; outside that scope, record not-applicable with the absence as the reason and claim nothing. When active, passing requires the report shape named honestly: Type I covers design at a point in time, Type II covers operating effectiveness over a period, and the material names which one exists, the period it covers, and the control objectives the customer's auditors rely on. A SOC 1 claim that never says which type, or a design-only Type I presented as if it proved a period of operation, fails. Evidence to cite: the SOC 1 report cover and period, the control objectives list, the user-entity responsibilities (complementary user entity controls) as published to customers. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-FRM-014: Framework: SOC 3 (public report honesty).

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:frm
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Framework check: SOC 3 (the public-facing trust services report). Applies when the product publishes or claims a SOC 3 report on any surface (website seal, marketing page, procurement answer). Passing requires the foundation to exist: a SOC 3 is the public summary of a SOC 2 examination against the Trust Services Criteria, so the underlying SOC 2 examination must exist, cover the same system and a stated period, and the public claim must match its scope and period. A SOC 3 seal or claim with no underlying SOC 2 examination behind it, or one whose dates or systems do not match the examination, fails outright. Evidence to cite: the published SOC 3 report, the underlying SOC 2 examination reference (type, period, auditor), the surface where the claim appears. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Framework check: SOC 3 (the public-facing trust services report). Applies when the product publishes or claims a SOC 3 report on any surface (website seal, marketing page, procurement answer). Passing requires the foundation to exist: a SOC 3 is the public summary of a SOC 2 examination against the Trust Services Criteria, so the underlying SOC 2 examination must exist, cover the same system and a stated period, and the public claim must match its scope and period. A SOC 3 seal or claim with no underlying SOC 2 examination behind it, or one whose dates or systems do not match the examination, fails outright. Evidence to cite: the published SOC 3 report, the underlying SOC 2 examination reference (type, period, auditor), the surface where the claim appears. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Framework check: SOC 3 (the public-facing trust services report). Applies when the product publishes or claims a SOC 3 report on any surface (website seal, marketing page, procurement answer). Passing requires the foundation to exist: a SOC 3 is the public summary of a SOC 2 examination against the Trust Services Criteria, so the underlying SOC 2 examination must exist, cover the same system and a stated period, and the public claim must match its scope and period. A SOC 3 seal or claim with no underlying SOC 2 examination behind it, or one whose dates or systems do not match the examination, fails outright. Evidence to cite: the published SOC 3 report, the underlying SOC 2 examination reference (type, period, auditor), the surface where the claim appears. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-FRM-015: Framework: ISO 9001 (quality management system).

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:frm
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Framework check: ISO 9001 (the quality management system standard). Applies when the organization claims a quality management system, or a customer's procurement requires one. Passing requires the operating habits in the material, not the certificate alone: documented, repeatable processes for the work the customer receives (delivery, support, release), records that the processes ran (reviews, approvals, release records), and a corrective action loop with teeth (nonconformities logged, root cause named, the fix verified, the record closed). Processes that exist only as a procedures binder, or a corrective action log where nothing ever closes, fails. Evidence to cite: the process documents with versions (map C17), run records sampled against them, the corrective action register with closed entries, the management review minutes. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Framework check: ISO 9001 (the quality management system standard). Applies when the organization claims a quality management system, or a customer's procurement requires one. Passing requires the operating habits in the material, not the certificate alone: documented, repeatable processes for the work the customer receives (delivery, support, release), records that the processes ran (reviews, approvals, release records), and a corrective action loop with teeth (nonconformities logged, root cause named, the fix verified, the record closed). Processes that exist only as a procedures binder, or a corrective action log where nothing ever closes, fails. Evidence to cite: the process documents with versions (map C17), run records sampled against them, the corrective action register with closed entries, the management review minutes. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Framework check: ISO 9001 (the quality management system standard). Applies when the organization claims a quality management system, or a customer's procurement requires one. Passing requires the operating habits in the material, not the certificate alone: documented, repeatable processes for the work the customer receives (delivery, support, release), records that the processes ran (reviews, approvals, release records), and a corrective action loop with teeth (nonconformities logged, root cause named, the fix verified, the record closed). Processes that exist only as a procedures binder, or a corrective action log where nothing ever closes, fails. Evidence to cite: the process documents with versions (map C17), run records sampled against them, the corrective action register with closed entries, the management review minutes. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-FRM-016: Framework: ISO 27701 (privacy information management, extension to ISO 27001).

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:frm
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Framework check: ISO 27701 (the privacy information management system, published as an extension to ISO 27001 and ISO 27002). Applies when the system processes personal data under an ISO 27001 frame and privacy duties need their own management system rather than a control row. Passing requires the PIMS shape in the material: the organization named in its privacy roles (PII controller for data it decides on, PII processor for data it handles for customers, both where both apply), the 27001 control set extended with the 27701 controller and processor controls, and the mapping from those roles to the privacy laws in scope (GDPR-style duties: lawful basis, subject rights, processor contracts) shown per role, not blended. A privacy program that cannot say which role the company holds for a given data set, or that claims 27701 without the underlying 27001 frame, fails. Evidence to cite: the role register per data set or product, the extended control mapping, the processor contract terms (map C15, C24), the privacy policy set (map C17). Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Framework check: ISO 27701 (the privacy information management system, published as an extension to ISO 27001 and ISO 27002). Applies when the system processes personal data under an ISO 27001 frame and privacy duties need their own management system rather than a control row. Passing requires the PIMS shape in the material: the organization named in its privacy roles (PII controller for data it decides on, PII processor for data it handles for customers, both where both apply), the 27001 control set extended with the 27701 controller and processor controls, and the mapping from those roles to the privacy laws in scope (GDPR-style duties: lawful basis, subject rights, processor contracts) shown per role, not blended. A privacy program that cannot say which role the company holds for a given data set, or that claims 27701 without the underlying 27001 frame, fails. Evidence to cite: the role register per data set or product, the extended control mapping, the processor contract terms (map C15, C24), the privacy policy set (map C17). Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Framework check: ISO 27701 (the privacy information management system, published as an extension to ISO 27001 and ISO 27002). Applies when the system processes personal data under an ISO 27001 frame and privacy duties need their own management system rather than a control row. Passing requires the PIMS shape in the material: the organization named in its privacy roles (PII controller for data it decides on, PII processor for data it handles for customers, both where both apply), the 27001 control set extended with the 27701 controller and processor controls, and the mapping from those roles to the privacy laws in scope (GDPR-style duties: lawful basis, subject rights, processor contracts) shown per role, not blended. A privacy program that cannot say which role the company holds for a given data set, or that claims 27701 without the underlying 27001 frame, fails. Evidence to cite: the role register per data set or product, the extended control mapping, the processor contract terms (map C15, C24), the privacy policy set (map C17). Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-FRM-017: Framework: CMMC (Cybersecurity Maturity Model Certification), named and leveled.

- Level: 1
- Severity if failed: high
- Rubric ref: rubric:compliance:frm
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Framework check: CMMC (Cybersecurity Maturity Model Certification), the named item for the defense contracting slot. This item supersedes the CMMC slot wording inside COMPLIANCE-PSD-003 and COMPLIANCE-PSD-004: those items keep the scope gate, and this item carries the citable substance. Applies only when defense contracting enters scope; dormant otherwise, and never claimed without it. Passing requires the level machinery named in the material: the level that applies (Level 1, the 15 FAR 52.204-21 practices for Federal Contract Information, annual self-assessment; Level 2, the 110 NIST SP 800-171 Rev 2 requirements for Controlled Unclassified Information, assessed by a C3PAO certification assessment for prioritized programs or by self-assessment for the defined subset the contract allows; Level 3, Level 2 plus 24 NIST SP 800-172 requirements, assessed by DIBCAC), the information class that triggers it (FCI or CUI) identified in the system's data inventory, and the control substance evidenced through the CMMC addendum map (C1 to C24 against SP 800-171 practices). A CMMC claim that names no level, or a Level 2 claim resting on a self-assessment where the contract requires C3PAO certification, fails. Evidence to cite: the contract or scope memo naming the level, the FCI and CUI inventory (map C10), the assessment record (self-assessment affirmation in SPRS, C3PAO certificate, or DIBCAC result), the system security plan and POA&M (map C17, C6). Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Framework check: CMMC (Cybersecurity Maturity Model Certification), the named item for the defense contracting slot. This item supersedes the CMMC slot wording inside COMPLIANCE-PSD-003 and COMPLIANCE-PSD-004: those items keep the scope gate, and this item carries the citable substance. Applies only when defense contracting enters scope; dormant otherwise, and never claimed without it. Passing requires the level machinery named in the material: the level that applies (Level 1, the 15 FAR 52.204-21 practices for Federal Contract Information, annual self-assessment; Level 2, the 110 NIST SP 800-171 Rev 2 requirements for Controlled Unclassified Information, assessed by a C3PAO certification assessment for prioritized programs or by self-assessment for the defined subset the contract allows; Level 3, Level 2 plus 24 NIST SP 800-172 requirements, assessed by DIBCAC), the information class that triggers it (FCI or CUI) identified in the system's data inventory, and the control substance evidenced through the CMMC addendum map (C1 to C24 against SP 800-171 practices). A CMMC claim that names no level, or a Level 2 claim resting on a self-assessment where the contract requires C3PAO certification, fails. Evidence to cite: the contract or scope memo naming the level, the FCI and CUI inventory (map C10), the assessment record (self-assessment affirmation in SPRS, C3PAO certificate, or DIBCAC result), the system security plan and POA&M (map C17, C6). Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Framework check: CMMC (Cybersecurity Maturity Model Certification), the named item for the defense contracting slot. This item supersedes the CMMC slot wording inside COMPLIANCE-PSD-003 and COMPLIANCE-PSD-004: those items keep the scope gate, and this item carries the citable substance. Applies only when defense contracting enters scope; dormant otherwise, and never claimed without it. Passing requires the level machinery named in the material: the level that applies (Level 1, the 15 FAR 52.204-21 practices for Federal Contract Information, annual self-assessment; Level 2, the 110 NIST SP 800-171 Rev 2 requirements for Controlled Unclassified Information, assessed by a C3PAO certification assessment for prioritized programs or by self-assessment for the defined subset the contract allows; Level 3, Level 2 plus 24 NIST SP 800-172 requirements, assessed by DIBCAC), the information class that triggers it (FCI or CUI) identified in the system's data inventory, and the control substance evidenced through the CMMC addendum map (C1 to C24 against SP 800-171 practices). A CMMC claim that names no level, or a Level 2 claim resting on a self-assessment where the contract requires C3PAO certification, fails. Evidence to cite: the contract or scope memo naming the level, the FCI and CUI inventory (map C10), the assessment record (self-assessment affirmation in SPRS, C3PAO certificate, or DIBCAC result), the system security plan and POA&M (map C17, C6). Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-FRM-018: Framework: NIST AI RMF 1.0 (AI Risk Management Framework), named and structured.

- Level: 1
- Severity if failed: high
- Rubric ref: rubric:compliance:frm
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Framework check: NIST AI RMF (the NIST Artificial Intelligence Risk Management Framework, NIST AI 100-1, AI RMF 1.0), the named item for the AI risk management slot. Applies when the artifact builds, deploys, operates, or makes claims about an AI system or an AI-enabled feature; outside that scope, record not-applicable with the absence as the reason and claim nothing. The framework is voluntary and risk-based: it certifies nothing, and no AI RMF claim may be stated as a certification or a compliance pass. Passing requires the framework's core machinery visible in the material, cited by its real identifiers: four functions, GOVERN, MAP, MEASURE, and MANAGE, broken into 19 categories and 72 subcategories. GOVERN (categories GOVERN 1 to 6; subcategories 1.1 to 1.7, 2.1 to 2.3, 3.1 to 3.2, 4.1 to 4.3, 5.1 to 5.2, 6.1 to 6.2) is the organization-level machinery: the AI system inventory (GOVERN 1.6: "Mechanisms are in place to inventory AI systems and are resourced according to organizational risk priorities."), documented roles, responsibilities, and executive accountability for AI risk decisions (GOVERN 2.1, GOVERN 2.3), third-party AI risk policies and contingency processes (GOVERN 6.1, GOVERN 6.2), and processes for decommissioning and phasing out AI systems safely (GOVERN 1.7). MAP (categories MAP 1 to 5; subcategories 1.1 to 1.6, 2.1 to 2.3, 3.1 to 3.5, 4.1 to 4.2, 5.1 to 5.2) is the context record for each system: its intended purposes and context of use (MAP 1), its categorization (MAP 2), and its impacts to individuals, groups, communities, organizations, and society characterized (MAP 5). MEASURE (categories MEASURE 1 to 4; subcategories 1.1 to 1.3, 2.1 to 2.13, 3.1 to 3.3, 4.1 to 4.3) is the measurement record: methods and metrics identified and applied (MEASURE 1), the trustworthy characteristics evaluated (MEASURE 2, including MEASURE 2.11: "Fairness and bias - as identified in the MAP function - are evaluated and results are documented."), and mechanisms for tracking identified AI risks over time (MEASURE 3). MANAGE (categories MANAGE 1 to 4; subcategories 1.1 to 1.4, 2.1 to 2.4, 3.1 to 3.2, 4.1 to 4.3) is the treatment record: risks prioritized, responded to, and managed from the MAP and MEASURE output (MANAGE 1), AI risks and benefits from third-party entities managed (MANAGE 3), and incidents and errors communicated to relevant AI actors with response and recovery processes followed and documented (MANAGE 4.3). The seven trustworthiness characteristics the MEASURE function evaluates are the framework's own: valid and reliable, safe, secure and resilient, accountable and transparent, explainable and interpretable, privacy enhanced, and fair with their harmful biases managed. The work is organized as a profile: a current profile against a target profile, with the gaps between them owned and dated. An AI system that appears in no inventory, a model shipped with no measurement records behind it, or a fairness claim with no MEASURE 2.11 evaluation, fails. Evidence to cite: the AI system inventory, the current and target profiles with the gap list, the MAP context and impact records per system, the MEASURE test and evaluation records with their metrics, the risk tracking register, the MANAGE treatment and incident records, the third-party AI register (map C15, map C10), the incident response record (map C8). Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Framework check: NIST AI RMF (the NIST Artificial Intelligence Risk Management Framework, NIST AI 100-1, AI RMF 1.0), the named item for the AI risk management slot. Applies when the artifact builds, deploys, operates, or makes claims about an AI system or an AI-enabled feature; outside that scope, record not-applicable with the absence as the reason and claim nothing. The framework is voluntary and risk-based: it certifies nothing, and no AI RMF claim may be stated as a certification or a compliance pass. Passing requires the framework's core machinery visible in the material, cited by its real identifiers: four functions, GOVERN, MAP, MEASURE, and MANAGE, broken into 19 categories and 72 subcategories. GOVERN (categories GOVERN 1 to 6; subcategories 1.1 to 1.7, 2.1 to 2.3, 3.1 to 3.2, 4.1 to 4.3, 5.1 to 5.2, 6.1 to 6.2) is the organization-level machinery: the AI system inventory (GOVERN 1.6: "Mechanisms are in place to inventory AI systems and are resourced according to organizational risk priorities."), documented roles, responsibilities, and executive accountability for AI risk decisions (GOVERN 2.1, GOVERN 2.3), third-party AI risk policies and contingency processes (GOVERN 6.1, GOVERN 6.2), and processes for decommissioning and phasing out AI systems safely (GOVERN 1.7). MAP (categories MAP 1 to 5; subcategories 1.1 to 1.6, 2.1 to 2.3, 3.1 to 3.5, 4.1 to 4.2, 5.1 to 5.2) is the context record for each system: its intended purposes and context of use (MAP 1), its categorization (MAP 2), and its impacts to individuals, groups, communities, organizations, and society characterized (MAP 5). MEASURE (categories MEASURE 1 to 4; subcategories 1.1 to 1.3, 2.1 to 2.13, 3.1 to 3.3, 4.1 to 4.3) is the measurement record: methods and metrics identified and applied (MEASURE 1), the trustworthy characteristics evaluated (MEASURE 2, including MEASURE 2.11: "Fairness and bias - as identified in the MAP function - are evaluated and results are documented."), and mechanisms for tracking identified AI risks over time (MEASURE 3). MANAGE (categories MANAGE 1 to 4; subcategories 1.1 to 1.4, 2.1 to 2.4, 3.1 to 3.2, 4.1 to 4.3) is the treatment record: risks prioritized, responded to, and managed from the MAP and MEASURE output (MANAGE 1), AI risks and benefits from third-party entities managed (MANAGE 3), and incidents and errors communicated to relevant AI actors with response and recovery processes followed and documented (MANAGE 4.3). The seven trustworthiness characteristics the MEASURE function evaluates are the framework's own: valid and reliable, safe, secure and resilient, accountable and transparent, explainable and interpretable, privacy enhanced, and fair with their harmful biases managed. The work is organized as a profile: a current profile against a target profile, with the gaps between them owned and dated. An AI system that appears in no inventory, a model shipped with no measurement records behind it, or a fairness claim with no MEASURE 2.11 evaluation, fails. Evidence to cite: the AI system inventory, the current and target profiles with the gap list, the MAP context and impact records per system, the MEASURE test and evaluation records with their metrics, the risk tracking register, the MANAGE treatment and incident records, the third-party AI register (map C15, map C10), the incident response record (map C8). Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Framework check: NIST AI RMF (the NIST Artificial Intelligence Risk Management Framework, NIST AI 100-1, AI RMF 1.0), the named item for the AI risk management slot. Applies when the artifact builds, deploys, operates, or makes claims about an AI system or an AI-enabled feature; outside that scope, record not-applicable with the absence as the reason and claim nothing. The framework is voluntary and risk-based: it certifies nothing, and no AI RMF claim may be stated as a certification or a compliance pass. Passing requires the framework's core machinery visible in the material, cited by its real identifiers: four functions, GOVERN, MAP, MEASURE, and MANAGE, broken into 19 categories and 72 subcategories. GOVERN (categories GOVERN 1 to 6; subcategories 1.1 to 1.7, 2.1 to 2.3, 3.1 to 3.2, 4.1 to 4.3, 5.1 to 5.2, 6.1 to 6.2) is the organization-level machinery: the AI system inventory (GOVERN 1.6: "Mechanisms are in place to inventory AI systems and are resourced according to organizational risk priorities."), documented roles, responsibilities, and executive accountability for AI risk decisions (GOVERN 2.1, GOVERN 2.3), third-party AI risk policies and contingency processes (GOVERN 6.1, GOVERN 6.2), and processes for decommissioning and phasing out AI systems safely (GOVERN 1.7). MAP (categories MAP 1 to 5; subcategories 1.1 to 1.6, 2.1 to 2.3, 3.1 to 3.5, 4.1 to 4.2, 5.1 to 5.2) is the context record for each system: its intended purposes and context of use (MAP 1), its categorization (MAP 2), and its impacts to individuals, groups, communities, organizations, and society characterized (MAP 5). MEASURE (categories MEASURE 1 to 4; subcategories 1.1 to 1.3, 2.1 to 2.13, 3.1 to 3.3, 4.1 to 4.3) is the measurement record: methods and metrics identified and applied (MEASURE 1), the trustworthy characteristics evaluated (MEASURE 2, including MEASURE 2.11: "Fairness and bias - as identified in the MAP function - are evaluated and results are documented."), and mechanisms for tracking identified AI risks over time (MEASURE 3). MANAGE (categories MANAGE 1 to 4; subcategories 1.1 to 1.4, 2.1 to 2.4, 3.1 to 3.2, 4.1 to 4.3) is the treatment record: risks prioritized, responded to, and managed from the MAP and MEASURE output (MANAGE 1), AI risks and benefits from third-party entities managed (MANAGE 3), and incidents and errors communicated to relevant AI actors with response and recovery processes followed and documented (MANAGE 4.3). The seven trustworthiness characteristics the MEASURE function evaluates are the framework's own: valid and reliable, safe, secure and resilient, accountable and transparent, explainable and interpretable, privacy enhanced, and fair with their harmful biases managed. The work is organized as a profile: a current profile against a target profile, with the gaps between them owned and dated. An AI system that appears in no inventory, a model shipped with no measurement records behind it, or a fairness claim with no MEASURE 2.11 evaluation, fails. Evidence to cite: the AI system inventory, the current and target profiles with the gap list, the MAP context and impact records per system, the MEASURE test and evaluation records with their metrics, the risk tracking register, the MANAGE treatment and incident records, the third-party AI register (map C15, map C10), the incident response record (map C8). Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

## COMPLIANCE-FRM-019: Framework: NIST AI 600-1 (Generative AI Profile of the AI RMF), the generative AI companion.

- Level: 1
- Severity if failed: medium
- Rubric ref: rubric:compliance:frm
- Status: active
- Evidence types: source-quote, command-output
- Applicability: {"stacks": [], "artifactTypes": [], "predicate": "always unless the surface is absent, in which case record not-applicable with the absence as the reason"}
- Taxonomy: {"owasp": [], "cwe": [], "lens": "compliance"}

Pass criteria:

Evidence shows the check holds: Framework check: NIST AI 600-1 (Artificial Intelligence Risk Management Framework: Generative Artificial Intelligence Profile), the generative AI companion profile to COMPLIANCE-FRM-018. Applies when the artifact builds, deploys, operates, or makes claims about a generative AI capability (text, code, image, audio, or video generation, including a feature built on a third-party generative model); outside that scope, record not-applicable with the absence as the reason and claim nothing. The profile is voluntary and certifies nothing. Passing requires the profile's own machinery in the material: the twelve generative AI risks named and assessed for each generative capability, in the profile's own names: CBRN Information or Capabilities; Confabulation; Dangerous, Violent, or Hateful Content; Data Privacy; Environmental Impacts; Harmful Bias and Homogenization; Human-AI Configuration; Information Integrity; Information Security; Intellectual Property; Obscene, Degrading, and/or Abusive Content; Value Chain and Component Integration. For each applicable risk, the material shows which of the profile's 213 suggested actions are adopted and which are consciously not adopted, with the reason recorded: the actions carry identifiers keyed to the AI RMF subcategories they extend (GV-1.1-001 is the first suggested action for GOVERN 1.1; the MP, MS, and MG series key to MAP, MEASURE, and MANAGE), and they span 49 of the 72 AI RMF subcategories. Named machinery that must be visible where it applies: content provenance practices for generated output, with policies for measuring the effectiveness of the employed provenance methodologies (GV-4.3-001 names cryptography, watermarking, and steganography); organizational practices identifying the minimum criteria necessary for generative AI system incident reporting (GV-4.3-002); and a test plan and response policy, established before developing highly capable models, for periodically evaluating whether the model may misuse CBRN information or capabilities (GV-1.3-003). Confabulation is measured in generated output, not merely asserted absent. A generative feature shipped with no confabulation measurement, generated content carrying no provenance or disclosure practice, or a risk assessment that renames the profile's twelve risks into vaguer words, fails. Evidence to cite: the per-capability risk assessment against the twelve named risks, the suggested-action adoption register with its not-adopted reasons, the provenance configuration and output samples, the incident reporting criteria, the confabulation and misuse evaluation records. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

Fail criteria:

Evidence shows the check fails or no evidence is produced for: Framework check: NIST AI 600-1 (Artificial Intelligence Risk Management Framework: Generative Artificial Intelligence Profile), the generative AI companion profile to COMPLIANCE-FRM-018. Applies when the artifact builds, deploys, operates, or makes claims about a generative AI capability (text, code, image, audio, or video generation, including a feature built on a third-party generative model); outside that scope, record not-applicable with the absence as the reason and claim nothing. The profile is voluntary and certifies nothing. Passing requires the profile's own machinery in the material: the twelve generative AI risks named and assessed for each generative capability, in the profile's own names: CBRN Information or Capabilities; Confabulation; Dangerous, Violent, or Hateful Content; Data Privacy; Environmental Impacts; Harmful Bias and Homogenization; Human-AI Configuration; Information Integrity; Information Security; Intellectual Property; Obscene, Degrading, and/or Abusive Content; Value Chain and Component Integration. For each applicable risk, the material shows which of the profile's 213 suggested actions are adopted and which are consciously not adopted, with the reason recorded: the actions carry identifiers keyed to the AI RMF subcategories they extend (GV-1.1-001 is the first suggested action for GOVERN 1.1; the MP, MS, and MG series key to MAP, MEASURE, and MANAGE), and they span 49 of the 72 AI RMF subcategories. Named machinery that must be visible where it applies: content provenance practices for generated output, with policies for measuring the effectiveness of the employed provenance methodologies (GV-4.3-001 names cryptography, watermarking, and steganography); organizational practices identifying the minimum criteria necessary for generative AI system incident reporting (GV-4.3-002); and a test plan and response policy, established before developing highly capable models, for periodically evaluating whether the model may misuse CBRN information or capabilities (GV-1.3-003). Confabulation is measured in generated output, not merely asserted absent. A generative feature shipped with no confabulation measurement, generated content carrying no provenance or disclosure practice, or a risk assessment that renames the profile's twelve risks into vaguer words, fails. Evidence to cite: the per-capability risk assessment against the twelve named risks, the suggested-action adoption register with its not-adopted reasons, the provenance configuration and output samples, the incident reporting criteria, the confabulation and misuse evaluation records. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.

How to test:

Inspect the artifact against: Framework check: NIST AI 600-1 (Artificial Intelligence Risk Management Framework: Generative Artificial Intelligence Profile), the generative AI companion profile to COMPLIANCE-FRM-018. Applies when the artifact builds, deploys, operates, or makes claims about a generative AI capability (text, code, image, audio, or video generation, including a feature built on a third-party generative model); outside that scope, record not-applicable with the absence as the reason and claim nothing. The profile is voluntary and certifies nothing. Passing requires the profile's own machinery in the material: the twelve generative AI risks named and assessed for each generative capability, in the profile's own names: CBRN Information or Capabilities; Confabulation; Dangerous, Violent, or Hateful Content; Data Privacy; Environmental Impacts; Harmful Bias and Homogenization; Human-AI Configuration; Information Integrity; Information Security; Intellectual Property; Obscene, Degrading, and/or Abusive Content; Value Chain and Component Integration. For each applicable risk, the material shows which of the profile's 213 suggested actions are adopted and which are consciously not adopted, with the reason recorded: the actions carry identifiers keyed to the AI RMF subcategories they extend (GV-1.1-001 is the first suggested action for GOVERN 1.1; the MP, MS, and MG series key to MAP, MEASURE, and MANAGE), and they span 49 of the 72 AI RMF subcategories. Named machinery that must be visible where it applies: content provenance practices for generated output, with policies for measuring the effectiveness of the employed provenance methodologies (GV-4.3-001 names cryptography, watermarking, and steganography); organizational practices identifying the minimum criteria necessary for generative AI system incident reporting (GV-4.3-002); and a test plan and response policy, established before developing highly capable models, for periodically evaluating whether the model may misuse CBRN information or capabilities (GV-1.3-003). Confabulation is measured in generated output, not merely asserted absent. A generative feature shipped with no confabulation measurement, generated content carrying no provenance or disclosure practice, or a risk assessment that renames the profile's twelve risks into vaguer words, fails. Evidence to cite: the per-capability risk assessment against the twelve named risks, the suggested-action adoption register with its not-adopted reasons, the provenance configuration and output samples, the incident reporting criteria, the confabulation and misuse evaluation records. Cite the enforcing code with file:line, the config with its file, the live check with its output, or mark the control ABSENT.
