# 11-virtual-display

The virtual display session lifecycle policy, in Rust. A long job can run on a second screen, served by Shizuku, while the user keeps the real screen.

The shell (Java) owns the platform objects: the Shizuku binding, the display itself, and the capsule screen. This crate owns the policy: the session state machine every surface consults.

- `contract.rs`: the state and event vocabularies, with their wire words.
- `config.rs`: the plain settings values the shell passes in, each mapped from its named 01-config setting.
- `host.rs`: the facts the shell reports with every event. The shell measures, this crate decides.
- `policy.rs`: the state machine itself. One event in, one step out: the new state, a plain words line for the user, a diagnostics line, whether input is allowed, and whether a repair prompt is owed.

Pairing, permission, takeover, reboot loss, and idle end are planned states with plain words, never a silent stop. Shizuku does not survive a phone restart, so a changed boot count lands in the stopped state with the re-pairing prompt. Takeover means the assistant's input is off until the user hands the screen back. The background work switch gates every session start.
