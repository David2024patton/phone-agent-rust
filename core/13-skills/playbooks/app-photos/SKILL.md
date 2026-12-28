---
name: app-photos
description: Guides work inside the Google Photos app: browsing the photo grid, searching by place, date, or thing, viewing photos full screen, reading the date and place on a photo, and selecting photos to share or put in an album. Use when the user asks for a photo, wants to see one, or wants one shared or put in an album.
when: The owner asks for a photo, wants to see one, or wants one shared or put in an album
apps: com.google.android.apps.photos
tools: current_app, screen_summary, screen_capture, tap, long_press, scroll, swipe, type_text, launch_app, system_button
keywords: photos, pictures, album, camera, gallery
metadata:
  requires:
    bins: []
    env: []
---
Open with `launch_app` on com.google.android.apps.photos, then read `screen_summary`.
The main screen is a grid of photos, newest first; `scroll` moves back through time.
Use search with `type_text` for places, dates, or things the owner names.
Tap a photo to open it full screen; `screen_capture` helps when the owner wants to see what you see.
`swipe` moves to the next or previous photo while one is open.
`long_press` in the grid selects photos and brings up share, album, and archive actions.
Read the date and place line on an open photo before answering questions about it.
Share only the photos the owner named, to the person or app the owner named.
Never delete, archive, or empty the trash without the owner naming the exact photos.
Never turn backup off or change sharing settings for a whole library.
If a photo might be the wrong one of several similar shots, show it and ask first.
