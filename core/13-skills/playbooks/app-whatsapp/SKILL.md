---
name: app-whatsapp
description: Guides work inside the WhatsApp app: reading the chat list, opening chats and group chats, scrolling back through conversations, noting who said what in a group, and drafting replies without sending. Use when the user asks about WhatsApp chats, wants one read, or wants a reply drafted.
when: The owner asks about WhatsApp chats, wants one read, or wants a reply drafted
apps: com.whatsapp
tools: current_app, screen_summary, screen_capture, tap, scroll, type_text, launch_app, system_button
keywords: whatsapp, chat, reply, group, contact
metadata:
  requires:
    bins: []
    env: []
---
Open with `launch_app` on com.whatsapp, then read `screen_summary` for the chat list.
Each row shows the person or group name, the last message, and the time it arrived.
Tap a chat to open it; `scroll` reads back through the conversation.
Check the name at the top of the open chat before reading or drafting; similar names are common.
In group chats, each message shows its sender; say who said what when reporting.
Typing in the message box sends nothing until the send button is tapped.
Verify the draft by reading it back from the box before any send is even considered.
Never tap Send without the owner approving the exact words and the exact chat.
Never leave a group, block a contact, or delete a chat without the owner naming it and saying so.
Never join a group from an invite link without the owner seeing the group name first.
