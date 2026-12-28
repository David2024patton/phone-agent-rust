# 18-provider-router

David's router, in the provider layer between the agent loop and
the providers (16). When the harness runs on free models and one
hits its limit or fails, the router hands the conversation to the
next model and continues where it left off, seamlessly. Guardrails
in PLAN.md section 10: quota switches immediately, ordinary rate
limits retry first (bounded), a partial reply is never resent,
context windows are respected when picking the next model, the
fallback order is another provider's free model then the local
model then the user, and every switch is written to the
diagnostics log with its reason.

Phase 0 scaffold: naming and contracts only, no behavior yet. The
router lands with the harness phases, after the parity rebuild.
