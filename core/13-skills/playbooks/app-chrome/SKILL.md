---
name: app-chrome
description: Guides work inside the Chrome app: opening sites and searches from the address bar, reading pages a screen at a time, following links by their visible words, and switching between open tabs. Use when the user asks to look something up, open a site, or read a page.
when: The owner asks to look something up, open a site, or read a page
apps: com.android.chrome
tools: current_app, screen_summary, screen_capture, tap, scroll, type_text, launch_app, system_button
keywords: chrome, browser, website, search, webpage
metadata:
  requires:
    bins: []
    env: []
---
Open with `launch_app` on com.android.chrome, then read `screen_summary` to see the current tab.
Tap the address bar and use `type_text` for the address or the search words, then tap Go.
Wait for the page to settle, then read `screen_summary` again; pages often load in two steps.
`scroll` reads down the page a screen at a time; use `screen_capture` when the summary misses tables or prices.
Tap links by their visible words, never by guessing where they sit.
The tab count button at the top opens the tab list when the owner wants another open page.
Never type a password, card number, or bank detail into any page.
Never buy, book, or sign up for anything without the owner approving the exact final step.
If a page asks to allow notifications, location, or downloads, decline unless the owner asked for it.
Say plainly which site and page you are on when reporting back.
