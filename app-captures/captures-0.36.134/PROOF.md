# 0.36.134 emulator proof: the static frame

Proof APK built from the gated tree (badging
0.36.134 / 125, permanent signer), installed on a
fresh AVD (harness134, ubuntu-server, port 6606).
Onboarding walked with skips and no provider, the
same road as the 0.36.131 proof. Captures read by
the author before this note was written.

## The destinations, all in one window

- 01-home-assistant.png: home destination, Assistant
  mode, the shell's bar under it with Assistant
  marked.
- 02-pros.png: one tap on Pros. The Pros module sits
  in the socket, bar unmoved, Pros marked. No new
  window: the resumed activity is still
  HomeActivity, the same record as at launch.
- 03-settings.png and 04-crews.png: the same story
  for Settings and Crews.
- 07-home-code.png: Code tap shows the home
  destination in Code mode, Code marked.

## State kept across switches

- 02b-pros-scrolled.png and 06-pros-returned.png:
  Pros scrolled down, then Settings and Crews
  visited, then Pros again. The return frame is at
  the same scroll offset, pixel for pixel.
- 03b-settings-search.png: "pulse" typed into the
  Settings search box inside the module; the list
  filters (AH Rumble, Auto pulse).
- 05-settings-returned.png: after a Crews round
  trip, the Settings box still holds "pulse". The
  list under it shows the full set again, which is
  the module's onShow refresh, the same refresh the
  old activity ran on every return; the typed text
  itself is untouched.
- 10-back-to-home.png: Back pressed at Pros returns
  to the home destination inside the frame, same
  activity, Assistant marked.

## Mid-switch frames

09-mid-switch.mp4 is a screen recording across two
taps (home to Pros, Pros to Settings). Extracted
frames:

- 09a: home, Assistant marked.
- 09b: the very next frame is Pros fully in place,
  scrollbar still fading from its earlier scroll.
  No window-transition frame exists between them.
- 09c and 09d: the last Pros frame and the first
  Settings frame sit side by side the same way:
  content swapped in one frame boundary, the bar
  identical in place, only its mark moved.

## Instance evidence (evidence.txt)

- The task's history holds exactly one activity,
  ActivityRecord{240a789 ... HomeActivity}, at the
  start and after every switch. No PalsActivity,
  CrewsActivity, or SettingsActivity was ever
  created during the walk.
- dumpsys activity top at home, at Pros, and at
  Settings: the last 18 view instance hashes of
  HomeActivity's hierarchy, the bar subtree (bar
  root, divider, row, and the five cells with their
  icons and labels), are identical in all three
  dumps (evidence.txt lists them; the full
  HomeActivity hierarchy sections are in
  top-home.txt, top-pros.txt, top-settings.txt).
  Same views, not look-alike views: the bar was
  never rebuilt.

That is the difference from the 0.36.131 proof,
which measured only that the bars matched in size
and place. These are the same objects.
