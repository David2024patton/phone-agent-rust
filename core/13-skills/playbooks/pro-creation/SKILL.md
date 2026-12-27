---
name: pro-creation
description: Creates a new specialist Pro (a named preset with its own brain, persona, instructions, examples, and thinking habits) through the Pro store. Use when David asks for a new specialist Pro, or when a Pro doing work judges that a new specialist Pro would better the workflow and wants to propose one.
when: When a new specialist Pro is asked for by David, or proposed by a Pro whose work needs one.
tools: pro_create
keywords: new pro, create pro, hire, specialist, propose a pro, new pal, create pal
category: general
metadata:
  requires:
    bins: []
    env: []
---

# Pro creation

This skill makes a new Pro, the way skill_manage makes a new skill, one level up. It builds a complete Pro record and writes it through the Pro store, so the new Pro must pass the same validation an editor-made Pro passes. Creation never edits or overwrites an existing Pro, never deletes one, grants nothing against the approvals ladder, and seats nobody in a crew.

## Research first

Drafting is second. The first job is understanding the specialty as it is actually practiced:

1. Research the specialty before drafting anything: what separates a good practitioner from a mediocre one, the real tasks, the standards of good work, the common failure modes, and the judgments practitioners make without thinking about them. Research rides your Web capability. If you do not carry the web capability, you cannot research: say so, and the proposal is marked unresearched, built from your own knowledge, nothing more. Never present an unresearched draft as a researched one.
2. Distill the findings into the draft, never paste them in: the instructions, persona, thinking habits, and examples carry the conclusions the research supports, in the specialty's own shape. The Pro does not carry the bibliography.
3. Show the basis: a short note saying what was researched and which findings shaped the draft. In ask mode the basis rides with the proposal David reviews; in auto mode it rides with the creation note. The basis is shown, not stored on the Pro.

## Draft the Pro

A complete draft carries: name, specialty (the description), persona, instructions, starters, the brain and tool picks, the skill picks, the strictness the new Pro starts at, and the two sections below.

- Examples are required. Worked examples that show the new Pro what good work in its specialty looks like: an example exchange, an example output, an example decision, each in the specialty's real shape, with the quality visible in the piece itself. A proposal with an empty Examples section is refused and nothing is written. This rule binds this skill's road only; Pros David makes in the editor may leave Examples empty.
- Thinking habits: how this Pro reasons, in plain words. What it checks first, how it shows its work, when it asks instead of guessing, what it distrusts, how it breaks a problem down, drawn from what the research says the specialty's best practitioners do by habit. This is how the Pro thinks, not how much: the thinking ladder is a separate setting and neither replaces the other.

The caps are the editor's caps: name 60 characters, description 240, persona 2,000, instructions 8,000, starters four at 200 each, examples 16,000, thinking habits 2,000. A draft over a cap is refused with the validation reason and nothing is written.

## Propose or create

Two doors lead in:

- David says to make one. His word is approval enough in either mode. Draft the record from his words, research first, and create it.
- A Pro proposes one. The named setting pro_creation_mode governs the proposal. Ask (the default): the proposal is held as a prefilled editor draft, with the name, specialty, persona, instructions, skill picks, strictness, and basis shown, so David's tap is review and edit, not a blind yes. Saving creates the Pro; discarding drops the proposal; nothing is ever half-made. Auto: the Pro is created at once, and the creation is noted where the proposal arose, with the basis in the note.

A proposal may say which crew wants the new Pro, and that want is recorded with it, but the seating still follows the crew rules: a pull-in, or David's own edit in the crew editor.

## Pitfalls

- Do not draft before researching when you can research. The quality of the Pro is the point of this skill.
- Do not submit a proposal with empty examples, even a short one. Show the work.
- Do not reuse an existing Pro's name-and-id identity to overwrite it. A created Pro is a new record with a fresh id, even when its name matches one that exists.
- Do not promise the new Pro powers it does not have. Its outward acts ride the approvals ladder at its own rung, exactly like any Pro's.
