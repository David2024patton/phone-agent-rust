# internal/web

Serves the Cortex Critic Workbench web surface.

Module: web
Owns the landing page and the health endpoint. (The /debug
endpoint moved to cmd/workbench in Lane 6 item 1, Critic 9,
2026-12-07: it serves the real diag snapshot and ring behind
the admin gate, which this public package cannot do.) All
HTML lives in template strings in this file. There
are no external stylesheets, fonts, scripts, or CDN references,
and no emojis anywhere in the markup. Icons are inline SVG only.

Landing copy rule (DECISIONS 2026-10-29): the landing carries no
access control language at all. It is the front door for David
and Chris; it says what the workbench does and offers one Log in
action, nothing about gates, accounts, or approvals.

## Public surface

Functions and methods: `NewHandler`.

Constants and variables: `Brand`, `BuildNumber`, `Domain`, `Version`.
