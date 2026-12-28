---
name: app-calendar
description: Guides work inside the Google Calendar app: reading the schedule view, opening events to see the title, time, place, notes, and guests, watching for all day events and overlaps, checking the time zone, and adding events. Use when the user asks what is on, when something is, or wants an event added or moved.
when: The owner asks what is on, when something is, or wants an event added or moved
apps: com.google.android.calendar
tools: current_app, screen_summary, screen_capture, tap, scroll, swipe, type_text, launch_app, system_button
keywords: calendar, event, appointment, schedule, meeting
metadata:
  requires:
    bins: []
    env: []
---
Open with `launch_app` on com.google.android.calendar, then read `screen_summary` to see the current view.
The schedule view lists days and events in order; `swipe` moves between days and weeks.
Tap an event to see its full detail: title, time, place, notes, and who is invited.
To add an event, tap the plus button, then fill the title first, then the date and time with `type_text` and the pickers.
Check the time zone shown on the event before saving when the owner mentions travel.
Save once, then reopen the event and read it back to prove the title, day, and time are right.
Watch for all day events sitting at the top of a day; they are easy to miss in the summary.
Never delete or decline an event without the owner naming it and saying so.
Never invite people or share the calendar without the owner asking for exactly that.
If two events overlap, say so plainly and let the owner pick what moves.
