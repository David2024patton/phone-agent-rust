// Package fetchguard is the SSRF guard for every outbound fetch
// of a user-supplied URL in this project: the workbench's material
// fetcher (cmd/workbench) and the live page walker (cmd/walker)
// both validate targets here, so the policy exists exactly once.
//
// The policy: only http and https schemes, the host must resolve
// only to public addresses (every resolved address is checked, and
// a name that fails to resolve is refused, fail closed), and every
// redirect hop is re-validated the same way by the caller's
// redirect policy. Loopback, private (RFC 1918 and RFC 6598 shared
// space), link local, multicast, and unspecified addresses are all
// refused. The servers sit on a home LAN, so a user-supplied URL is
// never fetched, or navigated to, until it is proven public.
//
// This code began as the guard inside cmd/workbench/runs_api.go
// and was extracted verbatim (same refusal messages) when the
// walker needed the identical policy; the workbench keeps thin
// wrappers there so its test seams keep working.
package fetchguard

import (
	"context"
	"fmt"
	"net"
	"net/url"
)

// Resolver resolves a hostname to its addresses. It matches the
// shape of net.Resolver.LookupIP so tests can substitute a fake
// without touching real DNS.
type Resolver func(ctx context.Context, host string) ([]net.IP, error)

// DefaultResolver is the production Resolver: the system resolver.
func DefaultResolver(ctx context.Context, host string) ([]net.IP, error) {
	return net.DefaultResolver.LookupIP(ctx, "ip", host)
}

// UnresolvedError is a validation failure caused by the host
// name not resolving at all: the resolver errored, or answered
// with no addresses. It is NOT a policy refusal: the name may
// be perfectly public once DNS answers, so the two shapes must
// be tellable apart. A caller whose later stages re-validate
// at connect time (the provider dispatch guard) may let the
// call proceed on this error and fail there instead of
// refusing up front on a resolver hiccup; callers with no such
// later stage keep failing closed on it like any refusal. The
// message strings are the ones ValidateTarget has always
// produced; only the type is new.
type UnresolvedError struct {
	Host string
	// Err is the resolver's error, or nil when the resolver
	// answered with no addresses.
	Err error
}

func (e *UnresolvedError) Error() string {
	if e.Err != nil {
		return fmt.Sprintf("fetch: host %s did not resolve, refusing: %v", e.Host, e.Err)
	}
	return fmt.Sprintf("fetch: host %s resolved to no addresses, refusing", e.Host)
}

// Unwrap returns the resolver's error, or nil for the
// no-addresses shape.
func (e *UnresolvedError) Unwrap() error { return e.Err }

// Guard validates fetch targets. The zero value is usable and uses
// DefaultResolver with no allowlist.
//
// AllowHosts is an exact-hostname allowlist that admits a host
// without resolution checks. It is a test seam only: tests use it
// to admit a local test server (which binds loopback) explicitly.
// No configuration or environment path populates it in production.
type Guard struct {
	Resolver   Resolver
	AllowHosts map[string]bool
}

// IsPublicIP reports whether ip is a public address the fetch path
// may touch. IPv4-in-IPv6 forms are normalized first so a mapped
// loopback cannot slip past the checks.
//
// The RFC 6598 shared address space (100.64.0.0/10, which also
// carries tailnet addresses) is checked explicitly: some Go
// versions' IsPrivate does not cover it, and the documented
// policy of this guard refuses it. Relying on IsPrivate alone
// silently treated those addresses as public.
func IsPublicIP(ip net.IP) bool {
	if v4 := ip.To4(); v4 != nil {
		if v4[0] == 100 && v4[1]&0xC0 == 0x40 {
			return false
		}
		ip = v4
	}
	if ip.IsLoopback() || ip.IsPrivate() || ip.IsUnspecified() ||
		ip.IsLinkLocalUnicast() || ip.IsLinkLocalMulticast() || ip.IsMulticast() {
		return false
	}
	return true
}

// ValidateTarget proves one URL (an initial target or one redirect
// hop) is fetchable: scheme, host, and every address the host
// resolves to.
func (g Guard) ValidateTarget(ctx context.Context, raw string) error {
	u, err := url.Parse(raw)
	if err != nil {
		return fmt.Errorf("fetch: unparseable URL: %w", err)
	}
	if u.Scheme != "http" && u.Scheme != "https" {
		return fmt.Errorf("fetch: scheme %q refused, only http and https are fetched", u.Scheme)
	}
	host := u.Hostname()
	if host == "" {
		return fmt.Errorf("fetch: URL has no host")
	}
	if g.AllowHosts[host] {
		return nil
	}
	if ip := net.ParseIP(host); ip != nil {
		if !IsPublicIP(ip) {
			return fmt.Errorf("fetch: host %s is a non-public address", host)
		}
		return nil
	}
	resolve := g.Resolver
	if resolve == nil {
		resolve = DefaultResolver
	}
	ips, err := resolve(ctx, host)
	if err != nil {
		return &UnresolvedError{Host: host, Err: err}
	}
	if len(ips) == 0 {
		return &UnresolvedError{Host: host}
	}
	for _, ip := range ips {
		if !IsPublicIP(ip) {
			return fmt.Errorf("fetch: host %s resolves to non-public address %s, refusing", host, ip.String())
		}
	}
	return nil
}
