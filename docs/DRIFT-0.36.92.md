# DRIFT 0.36.92: skill and plugin marketplace install flow (KG34)

## What shipped

- New module core/36-marketplace (pa-marketplace),
  one job per file: config (the marketplace
  configuration built from named settings), diag (the
  Beacon event names), model (one listing, one install
  record, the plain failure words), catalog (catalog
  document parsing, search, origin identity, installed
  matching), install (the pre-fetch install check with
  plain refusals). Eleven unit tests in the crate.
- Named settings in core/01-config:
  marketplace_catalog_url (default empty, no catalog
  configured), marketplace_bundle_base_url (default
  empty, relative bundles resolve beside the catalog),
  marketplace_fetch_timeout_ms (20000),
  marketplace_listing_cap (200),
  marketplace_description_max_chars (300).
- app-core marketplace_jni: four thin wires
  (nativeMarketplaceConfigJson,
  nativeMarketplaceCatalogJson,
  nativeMarketplaceInstallJson,
  nativeMarketplaceRemoveJson). Install lands through
  the one skill store: pa-skills save_user (the
  skill_manage road), the pin written by name plus
  source because the owner tapped Install, and one
  record in marketplace-installs.json beside the pins
  file. Remove deletes through the same store,
  forgets the pin, and drops the record.
- Java: MarketplaceActivity (search field, listing
  rows with source and description, an Installed mark
  and Install or Remove button per row, a detail
  dialog showing name, source, publisher, version,
  kind, and the declared contents, with the note that
  installing grants no approvals), a Settings row
  under Playbooks, and the manifest entry. Fetches
  run on a worker thread with the named timeout.
- Telemetry: marketplace_opened,
  marketplace_catalog_loaded, marketplace_installed,
  marketplace_removed, marketplace_failed through the
  app telemetry channel (Beacon). Event names and
  counts only, never a listing's text or a query.
  Every refusal also logs its plain cause on the diag
  channel.

## The original's shape, and where ours differs

The original (plugins/ in the study clone) serves
PluginListings from marketplace sources (three
default GitHub marketplace repos plus user-added
ones, with a featured list first), downloads and
inspects the real bundle (plugin.json manifest,
contents across instructions, skills, MCP servers,
hooks, and agents, SHA-256 digest over the bundle),
installs into a PluginStore with an InstalledPlugin
record keyed by origin identity, and matches catalog
entries to installed records by that identity.

Deliberate differences:

- One install path into the one skill store. Ours
  has no separate plugin runtime store, so a listing
  in this build carries one skill: its bundle is the
  skill's SKILL.md text, validated whole by the same
  validator skill_manage uses, landed as a user
  skill, and identified by its pin (name plus
  source), with the marketplace record beside the
  pins carrying source, version, catalog door, and
  install time. A plugin listing whose declared
  contents include anything beyond its skill (an MCP
  server, a hook, an agent) is refused in plain words
  before any fetch, rather than half landed. Landing
  those component kinds waits on stores for them.
- The bundle digest and the prepare-then-install
  two-step are folded into one step: the fetched
  bundle text is validated whole at landing, and a
  bundle whose own frontmatter name differs from the
  listing name lands under the bundle's name (the
  original's rule that the bundle is the truth), with
  the difference logged on the diag channel.
- The catalog door is a single named setting, not
  the original's three default GitHub marketplace
  repos: no live external catalog is baked in as the
  only road. A catalog document is a JSON array of
  listings (or an object with a listings array), so a
  local or stub catalog is a full proof road. User
  added marketplace sources and featured sections
  are not ported; the one configured door is the
  source in this build.
- Installing never grants approvals and never widens
  any tool's authority: a marketplace skill's
  allowed-tools list is data, exactly as it is for
  skill_manage, and the detail dialog says so.

## Proof

- Gates: see the PR receipts comment for the counts
  of record (cargo test workspace, clippy, fmt,
  full-tree javac).
- Server release build: queued behind the
  serialized waiter on ubuntu-server
  (queue-build-0.36.92.sh, tree hash-verified
  identical, 1084 files) at dispatch, with the
  server load average above 100 and dozens of lane
  scripts ahead in the count the waiter uses. The
  APK numbers and sweeps are therefore not claimed
  in this record; they land in the PR receipts when
  the build finishes.
- Emulator proof against the local stub catalog
  waits on that APK. It stays unproven in this
  record, with the exact proof steps under
  PHONE-PROOF below, rather than claimed.

## PHONE-PROOF remainder

- Emulator proof (harness92, adb port 6184, stub
  catalog at scratch/stub-03692 served on the
  emulator host): set marketplace_catalog_url to
  the stub catalog URL in the app settings file,
  install the 0.36.92 APK, verify dumpsys
  versionCode 135, open Settings then Marketplace,
  confirm both stub listings show, install
  echo-helper, confirm it reads Installed and
  appears in Playbooks pinned, then remove it from
  the detail dialog and confirm it is gone. This
  proof is queued behind the server build above.
- A real public catalog is David's end test, not
  this lane's: set marketplace_catalog_url in the
  app settings file to a real catalog document,
  open Settings, then Marketplace, confirm the
  listings load, install one, confirm it appears in
  Playbooks pinned and usable, then remove it from
  the Marketplace detail dialog and confirm it is
  gone from Playbooks.
- Multi-component plugin bundles (MCP servers,
  hooks, agents) stay refused in this build by
  design; there is nothing to phone-test until a
  later lane lands stores for those components.
