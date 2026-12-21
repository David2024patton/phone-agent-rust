# 09-perception

The screen reading family (Phase 8): `current_app` names the app in front, `screen_summary` turns the accessibility tree into a compact written summary, and `screen_capture` takes a screenshot for the model. Design taken from ClosePaw's Perceptor.

The safety shape: masking is judged per window through the approvals tier book (12-approvals) before any node in that window is read, so blocked floor and blocked category apps (banking, authenticator, crypto) render one placeholder line naming only the kind of app. The raw tree never reaches the model, a password node's text is never rendered, and a capture of a masked app is refused before the host is ever asked. Every screenshot that runs has already passed the non-waivable screenshot ask in the approvals ladder.

The crate is transport free: the shell implements the `ScreenHost` seam (accessibility snapshot, foreground app, capture) and passes plain config values in, mirroring the 01-config perception settings. One job per file: `contract` (the tool table), `config`, `tree` (the snapshot wire model), `filters` (tree pruning under the caps), `mask` (tier verdicts), `summary` (rendering and truncation), `host` (the seam), `capture` (the capture judge), `tools` (the runners and definitions).
