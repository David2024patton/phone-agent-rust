# Module 30-global-proxy

The global proxy rule for provider traffic (parity item KG13),
a port of the original AndroidHarness proxy model
(`llm/ProviderControls.kt` ProviderProxy and
`llm/ProviderNetwork.kt`).

One proxy shape serves both scopes: a per-provider proxy
(KG9, still open) and the single global proxy edited from
the Providers screen's Global proxy row. Resolution lives in
`resolve`: a per-provider DIRECT or CUSTOM setting wins over
the global one; a per-provider INHERIT (or no per-provider
setting at all) falls through to the global setting; a global
INHERIT means the system default route. A proxy that fails
validation refuses the connection; provider traffic never
silently falls back to direct, matching the original.

Every bound comes from `pa-config` settings
(`global_proxy_*` in core/01-config); nothing here is hard
coded. Diagnostics and telemetry carry event names and the
mode and type only, never the host, port, or credentials.
