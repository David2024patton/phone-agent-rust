# DRIFT 0.36.36 - NG24: memory organisation

## What was ordered

Close parity ledger item NG24: the original gives every memory a
category, a folder, a pin, an on/off switch, trigger words, and an
only-when-triggered flag; ours had none of those concepts. Build one
for one in the store, the recall path, and the memory UI surfaces,
matching the original's behavior, caps, and strings from source.
NG25 (sections and per-agent private memory), NG26 (digests and
graph), and NG27 (write hygiene) stay separate later releases; this
release lays the organisation fields they build on.

## What the original does (read from source this cycle)

From source/androidharness (MemoryRepository.kt,
MemoryOrganization.kt, db/Database.kt, ui/settings/MemorySection.kt):

- MemoryEntity carries category (default FACT), pinned (false),
  enabled (true), folder (null means the built-in folder named by the
  category), keywords (comma-separated, default empty), and
  triggerOnly (false).
- Categories are PROFILE, PREFERENCE, PROJECT, DECISION, FACT,
  stored uppercase; an unknown stored value falls back to FACT.
  Built-in folder names match the category names, singular or
  plural, any case.
- Folders: names up to 40 characters, at most 50 folders. Refusals,
  in the original's words: "Enter a folder name.", "Keep folder
  names within 40 characters.", "Folder names can't contain commas
  or control characters.", "\"X\" is already a built-in folder.",
  and "You can have up to 50 folders."
- Keywords: at most 12 trigger words, each up to 40 characters,
  split on commas, newlines, or semicolons, matched as whole words
  or whole phrases only. Refusals: "Use at most 12 trigger words."
  and "Keep each trigger word within 40 characters."
- Trigger-only needs at least one trigger word: "Add at least one
  trigger word, or turn off \"Only when triggered\"."
- The prompt builder leaves out disabled memories and trigger-only
  memories whose words did not come up, ranks pinned first, then
  keyword hits, then text relevance, then profile and preference
  categories. Explicit recall and search still find trigger-only
  memories.
- Deleting a folder moves its memories (to a chosen folder or back
  to their category folders); it never deletes the memories.

## What was built

- core/14-memory gains src/org.rs: the Organisation record
  (category, folder, pinned, enabled, keywords, trigger_only), the
  five categories, folder and keyword checks with the original's
  refusal words, whole-word keyword matching, and the caps as an
  OrgCaps settings record. Unit tests carry the original's
  MemoryOrganizationTest and MemoryWorldBookTest cases.
- The store migrates in place: category, folder, pinned, enabled,
  keywords, and trigger_only columns are added when missing, so a
  memory written by the shipped build loads with the sane defaults
  (FACT, built-in folder, unpinned, enabled, no words, not
  trigger-only). A memory_folders table holds custom folders.
  Store calls cover add_organised, set_organisation, set_pinned,
  set_enabled, create/rename/delete folder (delete moves memories),
  and move_memories. A migration test builds a pre-NG24 database
  with a sealed memory and reads it back intact.
- Recall honors organisation: disabled memories are never selected;
  trigger-only memories join the pool only when a trigger word hits
  the question as a whole word or phrase; ranking is pinned first,
  then keyword hit, then word score, then newest. The recall bullet
  now names the folder label, like the original's prompt lines.
- The sealed export format carries the organisation fields with
  serde defaults, so older exports still open, and import restores
  organisation through the lenient normalizer.
- Agent tools: remember gains category, folder, keywords,
  trigger_only, and pinned; a new memory_organise tool (world
  acting, same class as remember and forget) re-organises an
  existing memory. Refusals surface the original's plain words.
- JNI: nativeMemoryListJson rows carry the organisation fields,
  the folder label, the folder list, and the categories;
  nativeMemoryOrganise and nativeMemoryFolders are new seams.
  Diagnostics carry ids and counts only, never memory text.
- MemoryActivity: folder filter chips (All folders, the five
  category labels, then custom folders), an empty-folder line, a
  Folders card with New folder, Rename, and Delete folder (the
  delete dialog says memories move, nothing is deleted), row meta
  with the folder label plus Pinned and Disabled marks, a triggers
  line ("Only when: X" or "Triggers: X"), and row buttons Organise,
  Pin/Unpin, Disable/Enable beside Edit and Forget. The Organise
  dialog carries the original's help strings for trigger words and
  only-when-triggered, and surfaces the core's refusal text.
- Caps are named settings: memory_folder_name_max_chars (40),
  memory_folder_max_count (50), memory_keywords_max_count (12),
  memory_keyword_max_chars (40).

## What this release is not

- No sections and no per-agent private memory (NG25). The scope,
  section, and agentId columns of the original are not built here;
  Organisation is the seam they attach beside.
- No digests, summaries, or memory graph (NG26).
- No write hygiene (NG27): the enabled-count trim, consolidation,
  and use-score decay are not built. Recall keeps this build's word
  score in place of the original's use score.

## Ahead positions kept

- The memory store stays backup-excluded (backup_rules.xml and
  data_extraction_rules.xml still exclude memory/) and sealed; the
  organisation columns hold plain values, the memory text stays
  sealed exactly as before.
