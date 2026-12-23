---
name: app-messages
description: Guides work inside the Google Messages app: reading conversation threads, scrolling back through older texts, searching by person or by a word from a message, and drafting messages without sending. Use when the user asks about texts, wants a thread read, or wants a message drafted.
when: The owner asks about texts, wants a thread read, or wants a message drafted
apps: com.google.android.apps.messaging
tools: current_app, screen_summary, screen_capture, tap, scroll, type_text, launch_app, system_button
keywords: messages, text, sms, texting, thread
metadata:
  requires:
    bins: []
    env: []
---
Open with `launch_app` on com.google.android.apps.messaging, then read `screen_summary`.
The home screen lists conversations, most recent first, each with a name or number and a preview.
Tap a conversation to open the thread; `scroll` reads back through older messages.
Read who sent each message before reporting; group threads mix several people.
Use search with `type_text` when the owner names a person or a word from the message.
Typing a draft in the message box sends nothing until the send button is tapped.
Verify the recipient name or number at the top of the thread before drafting anything.
Never tap Send without the owner approving the exact words and the exact person.
Never delete a conversation or a message without the owner naming it and saying so.
If a text asks for money, codes, or personal details, stop and warn the owner before replying.
