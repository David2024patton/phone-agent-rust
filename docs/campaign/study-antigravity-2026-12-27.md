# Study: Google Antigravity mobile app (David's screenshots, 2026-12-27 02:09 EST)

Source: four screenshots David took of the Antigravity Android app on his phone.
Filed because David said: "Anti gravity did what I was trying to do. I guess we can jack it."

## What the screenshots show

1. Home: "No Conversations. Start a new thread to begin working with
   Antigravity." One button: New Thread. Composer reads "Ask anything, or
   start a run."
2. A device filter at the top: "All devices" dropdown, beside filter and
   profile buttons.
3. Devices sheet: search field; rows "All devices" (checked) and "Remote";
   the line "No devices connected"; one action row, "Connect a Computer...".
4. Pairing screen: "Scan QR code. Enable Remote Control first. In
   Antigravity on your computer, open Settings > Application > Remote
   Control and turn on Remote Control to show the QR code." One button:
   Scan QR code.

## The pattern

- The phone is the seat. You start threads and runs from the phone.
- The computer is the arm. The agent's work runs on the connected machine.
- Pairing is one QR scan, gated by a named on/off setting on the computer
  side (Remote Control). No host names, ports, or keys typed on the phone.
- Devices are a first-class list with an All / Remote split and an honest
  empty state.

## What to jack for Alpha83 (pattern only, no code exists to copy)

1. QR pairing for reached machines (Phase 14 shape): a small companion or
   door on the computer shows a QR while its named remote-control setting
   is on; Alpha83 scans once and the machine joins its device list. This
   kills the type-a-tailnet-address-on-a-phone problem.
2. The Devices sheet as the picker shape: All devices / Remote split,
   search, honest "No devices connected" empty state, one connect row.
   Fits the QuickMenu connection rows we already ship.
3. "Start a run" language: the phone-side action is starting a run on a
   chosen machine, which matches the run record system already in the app.

## The honest difference

Antigravity's phone app is a remote control for a desktop agent; the
agent lives on the computer and the phone is thin. Alpha83's doctrine is
the other half as well: the harness itself lives on the phone (local
models, local tools, local memory), and computers are arms it reaches.
Google shipped the steering half of David's design. The phone-resident
half is still ours alone.

Status: study material only. Phase 14 pull-ahead remains David's call;
nothing here starts that build.

## Addendum, 2026-12-27 02:18 EST: skill packs inside the app

Fifth screenshot: a detail page for "Android CLI", version 1.0.16625370,
described as "Core tools and knowledge required to develop for Android."
State shown: Installed, with a check mark, and a Remove action below.

So Antigravity carries installable packs inside the app: one named unit
that bundles tools plus the knowledge to use them, with a version, a
one-line description, an installed state, and a remove action. That is
the shape of our KG34 item (skill and plugin marketplace install flow),
which sits open in the parity ledger.

Worth jacking: the detail page itself. Icon, name, version, one-line
description, state, one destructive action in red. It is also the shape
a Pro creation proposal or a bundled skill page could reuse, so one
detail-page pattern can serve skills, packs, and Pros.
