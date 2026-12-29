# internal/fetchguard

Is the SSRF guard for every outbound fetch
of a user-supplied URL in this project: the run core's material
fetcher (internal/runexec) and the live page walker (cmd/walker,
over internal/walk) both validate targets here, so the policy
exists exactly once.

The policy: only http and https schemes, the host must resolve
only to public addresses (every resolved address is checked, and
a name that fails to resolve is refused, fail closed), and every
redirect hop is re-validated the same way by the caller's
redirect policy. Loopback, private (RFC 1918 and RFC 6598 shared
space), link local, multicast, and unspecified addresses are all
refused. The servers sit on a home LAN, so a user-supplied URL is
never fetched, or navigated to, until it is proven public.

This code began as the guard inside runs_api.go (then part of
cmd/workbench, now the run core in internal/runexec) and was
extracted verbatim (same refusal messages) when the walker
needed the identical policy; the run core keeps thin wrappers
in internal/runexec so its test seams keep working.

## Public surface

Types: `Guard`, `Resolver`, `UnresolvedError`.

Functions and methods: `DefaultResolver`, `Error`, `IsPublicIP`, `Unwrap`, `ValidateTarget`.
