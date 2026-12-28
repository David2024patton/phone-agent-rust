# DRIFT 0.36.100: U4 providers list reorder

## What shipped

The Providers list is now one list under one persisted
order, a one-for-one port of the original's
ProviderListPreferences (source/androidharness
data/ProviderListPreferences.kt, SettingsRepository
moveProvider, ProviderRepository providers flow,
ProviderListCard Move up and Move down menu items).

- core/16-cloud-brain/src/provider_order.rs: the port.
  decode_order (JSON list of strings, distinct, bad input
  reads as empty), encode_order (JSON, distinct),
  apply_order (dedup by id, stable sort by order position,
  unlisted ids last in incoming order), move_order (the
  complete order is stored order plus available, distinct;
  the visible list is filtered to available and sorted by
  the complete order; the id swaps with its visible
  neighbor; bad direction, invisible id, or no neighbor
  returns the complete order unchanged). Eleven unit tests
  cover the original's cases, including the hidden-neighbor
  swap.
- core/01-config: the original's SettingsBackup caps on
  this order are named settings, provider_order_max_entries
  (100) and provider_order_max_id_chars (500), applied at
  the persistence edges (decode, encode, move result).
- app-core provider_jni: nativeProviderOrderConfigJson,
  nativeProviderOrderApplyJson, nativeProviderOrderMoveJson.
  Decode drops are written to the diag channel as counts
  only; no provider id ever rides a diag line.
- Java ProviderListOrder: the shell store. The order JSON
  lives under the provider_order key in its own prefs file;
  the class only persists and moves JSON across the seam,
  and emits the provider_order_moved telemetry pulse (event
  name only) on a kept move.
- ProvidersActivity: one list. Incoming order is the
  built-in Alpha83 card first, then the saved records in
  ProviderStore order (the original feeds accounts, the
  built-in, saved records, then local configs; ours carries
  the built-in and the saved records, the two kinds this
  screen has ever shown). The search filter and the Show
  disabled chip filter the visible set, the stored order
  sorts it, and every card carries Move up and Move down
  actions under it. A direction with no visible neighbor
  shows muted and does nothing, matching the original's
  disabled menu items. The section header now reads All
  providers, because the built-in card can move into the
  list body. The free router shelf keeps its own separate
  shelf order, unchanged.

## Deliberate differences from the original

- Enabled flags: the original's apply also maps each
  provider's enabled flag from a separate disabled id set.
  Ours stores the enabled flag on the provider record
  itself (ProviderStore.Record.enabled) and on
  ProviderSettings for the built-in card, so apply_order
  here orders ids only and the shell keeps its own flags.
  No second disabled set was built.
- Caps at the edge: the original refuses a settings
  backup whose stored order passes 100 entries or a
  500 char id. Ours has no backup surface for this store;
  the same caps are named settings and the overflow is
  dropped at decode, encode, and move instead of refused.
- Move surface: the original puts Move up and Move down
  in the card's overflow menu. Ours has no overflow menu
  on these cards (the built-in card's overflow opens a
  slot page), so the two actions are text links under
  each card, with the same enable rules.

## Proof state

PHONE-PROOF (emulator not run by this lane; the server is
under campaign memory load and this lane's gates ran
locally). David's end test, on the phone:

1. Add two or more providers (or use the ones saved), open
   Settings, Models & providers, Manage providers.
2. On the second provider card tap Move up. The card swaps
   with the one above it, the built-in Alpha83 card
   included when it is the neighbor.
3. Force stop and reopen the app, return to the Providers
   list: the new order is still shown (the order is
   persisted).
4. Turn a provider off in its edit form, with Show
   disabled off: the hidden provider is skipped by a move
   across it (move the card above it down; it swaps with
   the next visible card, not the hidden one).
5. The first card's Move up and the last card's Move down
   show muted and do nothing.

## Gates

Recorded in scratch/0.36.100-landing-state.md.
