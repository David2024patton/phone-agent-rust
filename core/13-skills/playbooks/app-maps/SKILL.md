---
name: app-maps
description: Guides work inside the Google Maps app: searching for places, reading place details such as the address, hours, and rating, checking travel time, and comparing routes before starting directions. Use when the user asks where a place is, how far it is, or wants directions started.
when: The owner asks where a place is, how far it is, or wants directions started
apps: com.google.android.apps.maps
tools: current_app, screen_summary, screen_capture, tap, scroll, type_text, launch_app, system_button
keywords: maps, directions, navigate, distance, traffic
metadata:
  requires:
    bins: []
    env: []
---
Open with `launch_app` on com.google.android.apps.maps, then read `screen_summary`.
Tap the search box and use `type_text` for the place name or address the owner gives.
Results show a list or pins; tap the result that matches the full name and town, not just the first one.
The place card shows the address, hours, rating, and the Directions button.
Tap Directions, then check the starting point is the current location unless the owner said otherwise.
Read the travel time and route summary out loud before starting anything.
Compare alternate routes when Maps offers them; tolls and highways are marked on each route.
Use `screen_capture` when the summary leaves out which route is which.
Never start navigation while the owner is already driving unless they asked for it.
Never share the live location or trip with anyone without the owner naming who.
