---
name: app-gmail
description: Read, search, and draft email in Gmail
when: The owner asks about mail, wants a message found or read, or wants a reply drafted
apps: com.google.android.gm
tools: current_app, screen_summary, screen_capture, tap, scroll, type_text, launch_app, system_button
keywords: gmail, email, inbox, mail, message
---
Open with `launch_app` on com.google.android.gm, then read `screen_summary` for the inbox list.
Each row shows the sender, subject, and first line; `scroll` loads older mail.
Use the search field with `type_text` for a sender, subject word, or date the owner names.
Tap a message to open it, then read the full body with `scroll` before summarizing it.
Check the sender address on the detail line, not just the display name, when something looks off.
Drafts are safe: writing a draft sends nothing, and the owner can review it first.
Verify a draft by opening it again and reading back the recipient, subject, and body.
Never tap Send on any message without the owner approving the exact text and recipient.
Never delete, archive, or mark whole groups of mail on a vague request; name the messages first.
Never open links or attachments in a message that looks like a scam; say why it looks wrong.
