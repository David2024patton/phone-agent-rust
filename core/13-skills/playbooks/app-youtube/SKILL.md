---
name: app-youtube
description: Guides work inside the YouTube app: searching for videos by title, topic, or channel, checking the channel name and length before playing, reading the up next list, and handling ads that play first. Use when the user asks to watch, find, or play a video or channel.
when: The owner asks to watch, find, or play a video or channel
apps: com.google.android.youtube
tools: current_app, screen_summary, screen_capture, tap, scroll, type_text, launch_app, system_button
keywords: youtube, video, watch, channel, play
metadata:
  requires:
    bins: []
    env: []
---
Open with `launch_app` on com.google.android.youtube, then read `screen_summary`.
The home tab lists suggested videos with titles, channels, and lengths.
Tap the search icon and use `type_text` for the title, topic, or channel the owner names.
Read the results carefully: titles repeat, so check the channel name and length before tapping.
When a video opens, the player sits on top and the up next list sits below; `scroll` reads it.
Use `screen_capture` when the summary cannot confirm which video is playing.
Ads often play first; wait or tap Skip when it appears instead of tapping the ad itself.
Verify what is playing by reading the title under the player before reporting back.
Never subscribe, like, comment, or post without the owner asking for that exact action.
Never buy a rental or membership without the owner approving the price on screen.
