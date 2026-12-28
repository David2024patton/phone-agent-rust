# Study: CLIProxyAPI hub guide (Theo, t3dotgg, gist shared by David 2026-12-27)

What it is: one always-on home computer holds the logins for several
Claude and Codex subscription accounts and runs CLIProxyAPI, which pools
them behind one API endpoint. Every other machine points its Claude Code
and Codex clients at that endpoint over Tailscale. The hub keeps the
OAuth auth fresh in one place (Claude auth breaks every 2 to 3 days) and
all traffic leaves from one residential address.

## Pieces worth mining

1. Session affinity. Prompt caches live per account. If a conversation
   hops accounts per prompt, it pays full cache writes again and again.
   Alpha83's router already switches only on a limit or failure, which
   is affinity-friendly; this names WHY that restraint is worth money.
2. Soonest-reset-first routing. His one custom fork: burn the account
   whose quota resets soonest, because whatever is left at a reset is
   lost. Directly usable as a rule for pooled free-tier quotas, in the
   free-shelf router and across David's own doors.
3. The hub shape itself. One home box holds the logins, everything else
   is a client over Tailscale, management panel shows pooled quota.
   Same shape as David's front door, pointed at subscription accounts
   instead of local models.

## The author's own cautions, on the record

He says plainly this might get an account banned and might break the
providers' terms, and gives two hard rules: never serve other people's
traffic through your subscriptions, and use subscription models only
inside the official clients. So: pattern is fine for David's own
machines and his own accounts. It is not a road for AlphaFlux customer
traffic; that stays on real API keys and his own models.

Status: study material only. Nothing installed or set up from this.
