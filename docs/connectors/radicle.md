# Connector case: Radicle (not built, on purpose)

Phase 12 step 1 asks for a one-page case per candidate.
This is Radicle's case, and its conclusion is that there
is nothing to build, for a reason in the shape of the
thing itself.

## What it is

Radicle is peer-to-peer git collaboration. There is no
server to connect to, no account to sign in to, and no
OAuth or token door. A Radicle identity is a key pair
held on the device; repositories live on a gossip
network of peers, addressed by that key identity, not
by an account on a service.

## Why there is no connector

Every other connector in this family exists because a
service holds the account and issues a credential the
app can store, check, and delete. Radicle has none of
those parts:

- No sign-in: there is no login flow for a connect
  button to run.
- No credential to store: the identity key is the
  account, and holding a user's peer identity key in
  the app's vault would make the app the account, a
  responsibility this app does not take on.
- No API to read from: repo, issue, and patch data
  lives on the peer network and is read through a
  Radicle node, not through a per-user REST API the
  phone can call with a token.

## What would change the answer

If David one day runs a Radicle node (a seed) on his
own server, the shape that fits this app is the same
one the server door uses: the node is his, its HTTP
surface is the door, and the connector case gets
written then, against that real surface. Until that
exists, Radicle stays the named exception in the
family: considered, understood, and deliberately not
built.

Context cost: zero. No tools, no settings, no crate.
