# Drift ledger: v0.13.0, Phase 3 model library and catalog

Successor to docs/DRIFT-0.12.0.md. That file's record stands
as the Phase 2 record. This file records what 0.13.0 changed:
Phase 3 wired the models.dev live catalog (the Phase 1 step 5
remainder) into the provider layer, the router, the picker,
and the context surfaces. The 1:1 mapping ledger
(docs/MAPPING-LEDGER.md) was updated in the same cycle; this
file carries the shape notes and the honest remainder.

## What shipped

The Rust core (core/16-cloud-brain, crate pa-cloud-brain):

- catalog.rs and catalog_parse.rs are new: a tolerant
  models.dev parser and the Catalog type with lookup,
  search, and list-price cost estimation. Lookup tries the
  mapped models.dev provider first (kilo to kilo,
  together to togetherai, the rest by identity or
  pass-through), then any provider carrying the model id.
  Pollinations is not in models.dev and maps to nothing.
- Sanity, per plan Phase 1 step 5: a window or max-output
  of 0 stays unknown; a value above the named ceiling
  catalog_window_sanity_max (10,000,000) is refused down to
  unknown at parse time, never handed to the router.
- A bundled snapshot ships in the crate
  (assets/catalog-snapshot.json, 309,828 bytes, 843 models:
  the kilo and openrouter providers, trimmed), generated
  from the live feed by tools/make_catalog_snapshot.py.
  Its date is the named setting catalog_snapshot_date
  (2026-12-20). A first run offline has real windows for
  the whole free shelf from the snapshot alone.
- Named settings in core/01-config grew the catalog
  family: catalog_url (https://models.dev/api.json),
  catalog_refresh_interval_hours=24,
  catalog_fetch_timeout_ms=15000,
  catalog_window_sanity_max=10000000,
  catalog_snapshot_date=2026-12-20.

The JNI seam (app-core catalog_jni.rs, state.rs):

- nativeCatalogConfigJson, nativeCatalogLoad,
  nativeCatalogLookup, nativeCatalogSearch, and
  nativeCatalogEstimate. The serving catalog lives in app
  state; a valid cache load replaces the snapshot
  wholesale, junk is refused (-1) and the previous catalog
  keeps serving.

The Java shell:

- Catalog.java is the thin face over the natives (facts,
  hits, estimate, config), with a per-process memo for
  lookups. CatalogStore.java owns the on-device cache
  under filesDir/catalog/: refreshIfStale runs once at
  startup (App.onCreate), fetches in the background when
  the cache is missing or older than the named interval,
  and on any failure keeps the old cache and writes one
  diag line. ageLabel says which is serving: "Catalog
  updated <date>" with a cache, "Catalog snapshot
  <snapshotDate>" without one. Stale serves with its age
  shown, never silently.
- Router.java: candidate windows now resolve in order:
  the shipped preset default (David's named values) wins,
  then Catalog.lookup by the record's preset id (falling
  back to the record id), then 0 (unknown, never skipped).
  The same resolver is public and shared.
- ContextSheet.java: for a provider-served turn the Usage
  and Limits tabs show the serving model's real window
  (a router switch's serving door is preferred over the
  active selection), an unpublished window reads "window
  not published" instead of borrowing the local 4096, and
  the catalog age line sits under the window card. Local
  turns render exactly as before.
- ModelCatalog.remoteEntry now carries the resolved
  window, so the picker subtitle and the per-reply details
  show it too. PlusSheet's Context and Usage row divides
  by the serving window the same way.
- ModelPickerSheet plus the new CatalogRows.java helper:
  provider rows gain a facts line (window and max reply)
  and capability chips (Thinking, Tools, Images) only
  where the catalog asserts the flag; the Thinking-only
  filter is honest now (it hides only rows the catalog
  knows cannot reason; unknown and local rows stay), and
  its toggle persists. Search gains a "From the catalog"
  section: hits across all providers with window, price
  or Free, and chips; a tap selects the model when a
  configured provider maps to that catalog provider, and
  otherwise says plainly to add the provider first. The
  section foot shows the catalog age.
- Cost honesty: when a provider turn's stream reported
  usage and the catalog lists prices for the answering
  model, the meta row appends "est. $X.XXXX" (list
  prices, Locale.US, 4 decimals). Free models, unpriced
  models, local turns, and routed turns (whose usage the
  shell does not hold) show nothing. It is an estimate,
  never a bill.
- OnboardingActivity's Explore tab gains a read-only Free
  shelf section from the catalog (windows, Free or price
  labels, chips), rendered only for entries the catalog
  actually carries.

## Live proof

DONE, live from this VM on 2026-12-20:

- The real models.dev feed was fetched here (330
  providers, about 7.3 MB). Parsed shelf facts:
  kilo/kilo-auto/free window 256000, max reply 32768,
  cost 0; kilo/openrouter/free window 200000 (the
  openrouter provider's own entry says max reply 8000,
  kilo's listing of it says 32768; both are carried, and
  the picker shows the entry for the door in hand);
  kilo nvidia/nemotron-3-ultra-550b-a55b:free window
  1000000, max reply 65536; kilo
  nvidia/nemotron-3.5-super-vl:free window 1000000 with
  the vision flag; kilo z-ai/glm-5.3 window 1048576, max
  reply 131072, list prices $1.40 / $4.40 per 1M; kilo
  meta/muse-ember-1.1 window 1048576, max reply 524288.
  Pollinations does not appear in the feed at all.
- The router window-skip is proven against a catalog
  window Phase 2 could not have known
  (core/18-provider-router/tests/catalog_window_skip.rs,
  in the workspace suite): liquid/lfm-3-1.7b:free resolves
  through the shipped bundled snapshot to window 262144;
  a 300,000-token conversation skips that door with the
  trail naming the window, and attempts GLM 5.3
  (1,048,576) instead. The same shelf carrying the
  Phase 2 window of 0 attempts the LFM door, as Phase 2
  behaved.
- Workspace gates at integration: cargo test --workspace
  all green (pa-cloud-brain 62 unit + 4 fixture,
  pa-config 15, pa-provider-router suites including the
  new proof test), clippy -D warnings exit 0, fmt clean,
  full build.sh green.

## Still open, with owners

- Endpoint pinning and re-confirmation (plan Phase 1
  step 5, second half) is NOT in this release. The
  catalog is used for facts (windows, flags, prices)
  only; no provider endpoint is read from it, so a
  catalog refresh cannot move a door today. The pinning
  rule lands when a surface first takes an endpoint from
  the catalog. Owner: Phase 1 remainder.
- The Usage screen stays a settings slot with no phase
  in the plan (the mapping ledger's live catalog row
  stays PARTIAL for that half alone).
- The meta-row estimate covers direct provider turns.
  Routed turns do not show one: the shell does not hold
  the serving stream's usage on that path yet. Owner:
  Phase 2 remainder.
- Catalog search covers the picker's search field. This
  release is the catalog half of Phase 3 (plan step 4
  plus the Phase 1 step 5 catalog remainder); the other
  Phase 3 steps keep the status the mapping ledger and
  docs/DRIFT-0.10.2.md record for them. The on-phone
  proof (plan step 6) waits for David's device, as every
  release from this VM does.
- The CHANGELOG had no 0.12.0 entry; one was added in
  this cycle from docs/DRIFT-0.12.0.md so the record is
  whole.
