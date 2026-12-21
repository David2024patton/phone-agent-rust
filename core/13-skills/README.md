# 13-skills (pa-skills)

SKILL.md playbooks: one folder per skill, each holding a
playbook for working in one app (or one job) with the phone's
accessibility driven hands. This crate parses the format,
loads the catalog, tracks owner approval, picks the playbook
a moment calls for, and builds the short index the model
sees.

## The format

A playbook is a folder named for the skill, holding one
SKILL.md file:

    ---
    name: app-maps
    description: Look up places and start directions
    when: The owner asks where a place is
    apps: com.google.android.apps.maps
    tools: tap, screen_summary
    keywords: maps, directions, traffic
    ---

    Body lines of plain guidance follow the closing fence.

- The file starts with a `---` line; the frontmatter ends at
  the next line that is exactly `---`.
- Fields are `key: value` lines. Known keys: name,
  description, when, apps, tools, keywords. Unknown keys are
  ignored. Apps, tools, and keywords are comma separated
  lists.
- The name must be a slug: first char a-z, the rest a-z, 0-9
  or -, at most 64 chars. The folder name must equal it.
- A description is required. The body is the text after the
  closing fence, leading blank lines trimmed.
- A body over the caller's byte limit is refused whole,
  never cut down. Every refusal is a plain words reason that
  names the problem.

## The trust rule

Playbooks that ship with the app are trusted. A playbook the
owner adds from a folder on disk loads only when the hash
(SHA-256 of the exact file text) matches the pin the owner
approved. No pin means it needs approval; a pin that no
longer matches means the text changed since approval and it
needs approval again. Pins live in one JSON file:
{"version":1,"approved":{name: hash}}.

## Module map

- model.rs: the Skill, Refusal, Catalog, and Source types.
- frontmatter.rs: parse_skill, declared_name, content_hash.
- builtins.rs: the include_str! table of shipped playbooks.
- catalog.rs: builtin_skills, scan_user_skills, load_catalog
  (built-ins first; a duplicate name is refused).
- pins.rs: PinStore and PinState (BuiltIn, Approved,
  NeedsApproval, Changed).
- trigger.rs: match_triggers and match_kind (foreground app,
  then /name mention, then keyword, as whole words).
- index.rs: build_index, the token capped index page
  (estimate: one token per four characters, rounded up).
- manifest.rs: manifest, the declared plus body-named tools
  and apps for one skill, deterministic.

## Built-in playbooks

Ten per-app playbooks live under playbooks/: app-settings,
app-files, app-calendar, app-photos, app-chrome, app-gmail,
app-messages, app-youtube, app-maps, app-whatsapp. They are
compiled in as data; editing one is editing its SKILL.md.
