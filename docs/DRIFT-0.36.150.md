# DRIFT 0.36.150: the Discover surface

David's tour orders (2027-01-01): the Discover
storefront in Gemini's shape, refined twice the
same morning (the Connectors and Skills tabs take
the Installed (N) / All (N) page shape with
overflow menus; the Skills tab carries a create
door). Later study blocks from the Claude, Hermes,
Grok, and Manus tours are recorded in the landing
note (docs/campaign/0.36.150-landing-state.md) as
notes only; the one direction change among them,
David's market-look order of 2027-01-01 04:55 EST
(photo-card treatment with real art for the market
surfaces), is recorded at the end of that note and
in the queue note, and changes nothing built here.

## What landed

- Three tabs (DiscoverActivity, DiscoverListActivity):
  Discover, Connectors, Skills. The Connectors and
  Skills tabs use the Installed (N) / All (N) page
  shape with overflow menus; search runs across
  all three tabs. Doors: a Discover row on the
  chat details sheet and a Discover door on the
  Providers screen (both stand until 0.36.148's
  left nav redesign gives the surface its own
  home).
- The catalog is generated, never typed
  (DiscoverCatalog, pure; DiscoverConfig holds the
  named values): the provider rows are the names
  AddProviderSheet.specFor actually resolves (the
  sheet's own connect test), so a row exists only
  when its plus opens a real connect form. Catalog
  names with no flow (A2Agent, OpenAI (Responses),
  the models.dev long tail) never appear.
- Kilo and Pollinations are not separate rows: both
  resolve to the one built-in pool, which is the
  single "Alpha83" built-in entry. The pool members
  stay listed on the Providers screen.
- Installed state is read from the same stores the
  existing screens read: ForgeConnections and the
  forge activities' own sign-in checks,
  ProviderStore, the ChatGPT account records, the
  MCP server list JNI, the Telegram KeyVault
  record, the skills catalog JNI, and the
  marketplace catalog door for listings. No second
  source of truth.
- The plus does the real connect or install
  (DiscoverActions); connected rows open the
  existing management screens. No dead rows.
- Skill badges come only from the pin state the
  store already reports: needs_approval reads
  "Needs approval", changed reads "Changed since
  approval". No other badge exists.
- The Skills tab create door: create with the
  assistant routes to agent-authored skills;
  create manually opens the skill editor
  (SkillsActivity create-manual extra).
- Real logos where assets exist, drawn letter
  tiles otherwise; images are never fetched at
  runtime.
- Gemini's Gems-to-skills migration notice has no
  equivalent here and is not copied.

## Side by side with the references

Matched:
- Gemini's three-tab storefront shape and the
  Installed / All page shape with overflow menus.
- Copilot's Sources page is the same catalog shape
  (real logo, one-line description, a connect
  action; their list includes MCP servers as
  sources, which matches our registry-driven
  catalog including MCP doors). Second reference,
  recorded at David's 2027-01-01 03:58 EST batch.
- Manus's Explore skills store and Connectors
  catalog repeat the same shape (categories, real
  logos, one-line descriptions, plus to add).

Deliberately not matched:
- Usage counts from a server (Manus shows "263k
  used" and the like). We have no honest count to
  show, so no count is shown.
- Illustrated cover art per skill (Manus). At
  build time our rows used real logos or drawn
  letter tiles only. David's later direction
  (2027-01-01 04:55 EST) asks for the photo-card
  treatment with real art on the market surfaces;
  that is recorded as direction for the surfaces
  named there, not retrofitted into this release.
- Copilot's Data Controls row (one row linking
  out to a web page) was considered and not
  taken: Alpha83 already carries real in-app
  data controls from the parity copy.

## Proof

- Gates at build (branch as built): cargo test
  --workspace 2,842 passed / 0 failed / 2 ignored
  (no Rust changed), clippy and fmt clean, javac
  667 classes, all 14 standalone Java suites
  green including DiscoverCatalogTest (55 checks).
- Emulator captures in app-captures/captures-0.36.150/
  (15 frames plus evidence.txt): category scroll,
  Connectors and Skills tabs, the Ollama plus to
  the real form to Connected, the echo-helper
  install to Installed, search narrowing, and both
  create roads. Two defects found and fixed
  in-release, each its own commit: the header bar
  swallowing the screen under a weighted ScrollView
  root (both Discover screens now use the app's
  ScrollView root chrome shape), and the Use my
  server preset missing its catalog description.

## Rebase onto 0.36.149 (landing, 2027-01-01)

This branch was built on 0.36.142. Landing rebased
it onto main 811536e (0.36.149 records), across
.143, .144, .145, .146 and .149. One conflict:

- VERSION: main sat at 140 / 0.36.149; this branch
  keeps its own 141 / 0.36.150.

Everything else auto-merged, and the merge is the
correct union by construction (the branch diff
against the new main is purely additive in the
door files): the Discover doors sit in
ChatDetailsSheet and ProvidersActivity beside the
.149 settings shape, and the .145 cache surface
and .146 updater surfaces are untouched; this
release adds no Rust. No hand adaptation was
needed beyond the VERSION pick. Full gates
re-ran on the rebased tree: cargo test
--workspace 2,876 passed / 0 failed / 2 ignored,
clippy exit 0, fmt exit 0, javac 689 classes, all
20 standalone Java suites pass, DiscoverCatalogTest
55 checks included.

## Remainders

- The Discover doors live on the chat details
  sheet and the Providers screen until 0.36.148's
  left nav redesign lands; the nav job gives the
  surface its own row.
- David's market-look direction (photo cards with
  real art, never stock filler) applies to this
  surface's Skills and Connectors tabs when a
  real picture exists, and to 0.36.156 Shopping
  and 0.36.159 Interest feed. Recorded in the
  queue note; not built here.
