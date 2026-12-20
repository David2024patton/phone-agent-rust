# 15-pals

Pal presets: brain choice, prompt, tools, strictness. Built-in Pals ship as data, not code.

Phase 4 behavior is live: built-in Pals load from `assets/pals.json`, user Pals and the active Pal id persist in a store file the caller roots at `pals.json` under the app files dir, and each Pal's effective strictness is computed against the permission ladder rung in force. A Pal's strictness is a floor it can raise, never a way past the ladder: a Pal carrying Full access takes effect only when the ladder itself is set to Full access. Tool sets are stored data only until Phase 6 (every Pal carries "none"), and strictness has no loosening effect until Phase 7. The feature sits behind the `pals_enabled` switch in 01-config (named opt-out, default on).
