---
name: capability-router
description: Routes a described task or situation to the skill, MCP server, or tool family that fits it, names the human decision points in that route, and stops without running anything. Use when the fitting capability for a job is unclear, when a job seems to need a capability that is not in the visible index, or when the user asks what can do a thing.
when: When the fitting capability for a job is unclear, or a needed capability is not in the visible index.
tools: skill_route, skill_view, skills_list
keywords: route, routing, which skill, capability, what can, find a tool, router
category: general
metadata:
  requires:
    bins: []
    env: []
---

# Capability router

Use this playbook when the job in front of you does not clearly match one capability you can already see. The router searches the full registries: every installed skill (including ones the index does not show), every MCP server, and every tool family. It recommends. It never runs the thing it recommends.

## Capability table

| Situation | Route | Why |
| --- | --- | --- |
| A playbook in the catalog fits the task | That skill, loaded with skill_view | The catalog is the first place to look |
| A skill is installed but not in the index (user-invocable only, or newly added) | That skill, by name | The index is a short list, not the whole registry |
| A job needs an outside service the phone tools do not cover | The MCP server registered for it | Servers extend what a run can reach |
| A job is plain file, screen, or device work | The tool family that owns it | Families are the built-in hands |
| A job spans more than one capability | A sequence, in the order the work flows | Name each step and its decision points |

## How to route

1. Say the situation in one plain sentence: what the user wants done, with what, and any limit they named.
2. Call the skill_route tool with that sentence.
3. For the top match, read its real definition before saying what it does: skill_view for a skill, the server's own tool list for an MCP server, the family's tool list for a tool family. Never describe a capability from its one-line summary alone.
4. Name the decision points the route carries: the approvals a step will ask for, the choices only the user can make, and anything irreversible.
5. Recommend the route and stop. The user, or a later step in the run, decides whether to take it.

## Decision points

Every route has them. Common ones: a tool that acts on the world asks first; a skill waiting for approval cannot load until the owner approves it; sending, spending, and deleting are the user's calls, not the router's. The reference file `references/decision-points.md` lists the ones to check by name.

## Pitfalls

- Do not say a capability is missing because the index does not show it. Ask the router; it sees the full registries.
- Do not rename or re-describe a capability from memory. Read the definition in front of you.
- Do not chain routes silently. If the answer is a sequence, say the sequence out loud with its decision points.
