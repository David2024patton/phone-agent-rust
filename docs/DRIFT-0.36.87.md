# DRIFT 0.36.87: Telegram remote control (KG27)

## What shipped

- core/32-telegram (pa-telegram), one module folder with
  tiny one-job files: config (every cap and label a named
  field), diag (Beacon event names, counts only), token
  (BotFather shape validation and redaction), client
  (the BotApi trait, the update parser with the private
  owner check, and the ureq HTTP client whose errors
  never carry the token or a URL), format (3,000
  character chunks, HTML escape with bold and pre,
  provider error wording), store (the durable gateway
  record), setup (the connection record and pairing),
  and gateway (poll, process, work, and deliver steps).
- The allowlist is the gate, exactly the original's
  shape: ingest accepts only a private chat where chat
  id equals user id equals the paired owner. Any other
  update is counted refused for diag and leaves nothing
  behind: no request row, no delivery, no reply. The
  crate test non_allowlisted_sender_does_nothing_and_
  says_nothing proves both halves.
- The bot token is a secret. It lives in KeyVault only,
  under the telegram_connection record, as the one
  encrypted connection record (setup.rs encode_for_vault
  is the only place it is written out, and its only
  caller is the shell's KeyVault write). It never enters
  settings.json (the settings save export refuses a
  document carrying a token field whole), the gateway
  store, a diag line, a telemetry pulse, or a backup.
  The connection record's Debug form prints the bot id
  alone, and outgoing text passes the redactor shape in
  token.rs. Tests use one obvious fake token only.
- Pairing: a 16 hex character code from 8 random bytes
  (the shell's SecureRandom on device), ten minute
  expiry, matched from a private /pair <code> or
  /start pair_<code>; confirming requires the account to
  own its chat and leaves the runtime off until the
  owner switches it on. The shell enforces the same
  window and single use: TelegramActivity stamps the
  code at Begin pairing, refuses a scan after ten
  minutes with the expired wording, and clears the
  code the moment a scan pairs (finisher seam fix at
  the 0.36.87 landing prep; the core challenge check
  in setup.rs carries the same rules for core callers). Reconnecting the same bot keeps
  the owner and offset; a different bot clears both.
- The gateway store is one JSON file written by temp
  file, sync, and rename. The offset advances in the
  same change as the requests it carried. Caps from the
  original: text over 12,000 characters rejected with a
  reply, prompt queue 100, terminal rows kept 200, sent
  deliveries kept 200, SENDING deliveries recover as
  PENDING when a message id is known and UNCERTAIN when
  it is not. Button actions are one shot: consumed
  atomically with message id and expiry checks, and a
  decision action carries the pending decision's
  fingerprint so a stale button cannot answer a
  different prompt.
- Commands: /start, /help, /status, /projects, /chats,
  /model, /new, /mode (ACT or PLAN only), /stop, /retry,
  /resume, /pause, /pair, /ask, /answer; any other slash
  command earns the unknown command reply. A plain
  message (or /ask) queues a prompt. The JNI step
  reports queued prompts in its answer; the shell runs
  them through the agent path and answers through
  nativeTelegramCompleteJson, which chunks and enqueues
  the reply for delivery. Telegram can only answer a
  decision a run already raised (publish_decision mints
  approve once / deny or the question's options, bound
  to that decision); it never creates an approval and a
  remote sender never gains a rung.
- Named settings: telegram_* in core/01-config covers
  the master switch, the runtime switch, mode, bot
  username, owner chat id, project and session
  selection, the Bot API door (telegram_base_url), the
  gateway file name, and every cap above plus poll
  timeout, backoff base and cap, and the delivery pause.
- The Telegram screen (Settings, Integrations, Telegram)
  connects the bot (validate, then KeyVault), begins and
  scans pairing, saves the non secret settings, drives
  one gateway step with Poll once, and lists the gateway
  requests on screen. That list is the proof surface.

## Honest gaps

- No always-on foreground service or boot receiver in
  this release. The original runs a specialUse
  foreground service with a wake lock and restores on
  boot when enabled; here the gateway step is driven
  from the Telegram screen (Poll once) and by callers of
  the step export. The step functions are the original's
  four loops in callable form, so a service shell can
  drive them without new core work.
- The shell-side run execution for a queued prompt is a
  seam, not a wired loop: the step answer lists queued
  prompts and nativeTelegramCompleteJson accepts the
  answer, but the Telegram screen does not itself start
  a chat run for a queued prompt. On the emulator proof
  the queued row on screen is the agent path boundary;
  driving a full run from it is part of the phone proof
  below.
- Menus: /projects, /chats, and /model answer through
  the bridge's menu_text seam; the StepBridge in
  telegram_jni has no menu, so those commands answer
  with the plain in-app selection line. Inline button
  menus with paging exist in the crate (menu_page,
  publish, edit, answer_callback, one-shot consume) and
  are exercised for decisions; project, chat, and model
  menus are not published yet.
- No attachment, image, or voice support in either
  direction, matching the original.
- Progress message editing (one progress message edited
  in place) is shaped in the store (progress_message_id)
  but the step does not publish progress edits yet;
  final replies are delivered as new messages.

## Deliberate differences

- The gateway runs as steps, not four resident loops
  (see the service gap above). Ordering, durability,
  and the caps are the original's.
- Chunking counts Rust chars rather than UTF-16 units;
  every multi byte character stays whole, which is
  stricter than the original's surrogate guard.
- The pairing scan is one batch per tap (the original
  polls inside a ten minute window). The code, expiry,
  and matching rules are the original's.

## Emulator proof outcome

Port 6134 was verified free on ubuntu-server
(2026-12-27). The server was oversubscribed at the time
(load average about 465 from sibling lanes): SSH banner
exchanges timed out and the tree rsync for the release
build was closed by the server twice. Under the lane
instructions the proof is therefore recorded as
PHONE-PROOF below instead of blocking. The stub door
shapes themselves are proven on the host by the crate
tests: poll_once_pulls_and_ingests (a stub getUpdates
batch with one allowlisted and one foreign update
ingests one and refuses one), allowlisted_plain_
message_reaches_the_agent_path, help_command_answers_
without_the_agent, and delivery_sends_and_marks_sent.
The stub door script for the emulator run is
scratch/telegram-stub-0.36.87.py in the landing scratch:
serve it on the server, point telegram_base_url at
http://10.0.2.2:<stub port> in the app, seed its updates
file with one allowlisted prompt (update_id 1, private
chat 424242) and one foreign prompt (update_id 2,
private chat 777), pair owner 424242 with a fake token
(123456:ABC-DEF1234ghIkl-zyx57W2v1u123ew11), and tap
Poll once: the screen must show 1 ingested, 1 refused,
the allowlisted request QUEUED, and the stub's sent log
must hold no reply for the foreign sender.

## PHONE-PROOF: the real-bot end test

A live Telegram account was not used for this release
and must not be used by an automated lane. On David's
phone, with the shipped APK:

1. Open Settings, Integrations, Telegram. Paste a real
   BotFather token, tap Connect bot. Expected: the bot
   username shows, the token field clears, and the
   status says the token is saved in the key vault.
2. Tap Begin pairing, send /pair <code> to the bot from
   the Telegram account to pair, tap Scan for pairing.
   Expected: the account pairs and the runtime stays
   off.
3. Switch Telegram runtime on, tap Save Telegram
   settings, then Poll once.
4. From the paired account, send /help. Poll once.
   Expected: the help text arrives in Telegram and the
   request row on screen reads Completed.
5. From the paired account, send a plain prompt. Poll
   once. Expected: the request queues for the agent on
   screen.
6. From any OTHER Telegram account, message the bot.
   Poll once. Expected: nothing arrives back, no request
   row appears on screen, and the poll line counts the
   update as refused by the allowlist.
7. Trigger a tool approval in a run started from
   Telegram and answer it with the Approve once button.
   Expected: the run proceeds one step and the same
   button pressed again earns the expired wording.
