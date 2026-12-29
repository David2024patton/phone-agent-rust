package runexec

// Provider dispatch transport guard (security gate round,
// 2026-12-04).
//
// The endpoint guard (provider_endpoint_guard.go) validates a
// member's saved endpoint once, at save time and again at
// route resolution. The dispatch clients then move the bytes,
// and two gaps sat in that movement:
//
//   - Redirects. The clients followed redirects with no
//     policy, so an endpoint that passed the guard could answer
//     302, 307, or 308 pointing at loopback, the LAN, or the
//     cloud metadata address and the workbench would follow
//     it, resending the panel material on 307 and 308.
//     fetchguard's contract puts every hop's validation on the
//     caller's redirect policy; the policy below is that
//     caller side.
//   - DNS rebinding at dial time. The guard validates what a
//     hostname resolved to when it checked; the panel
//     transports clone the default transport and re-resolved
//     at every dial (keep-alives are disabled, so every call
//     dials), never validated. An attacker name could answer
//     public at check time and private at dial time. Member
//     routes therefore dial through the guarded DialContext
//     below: it resolves through the guard's resolver,
//     validates every answer through fetchguard, and dials a
//     validated address, so the address that was validated is
//     the address that is dialed. The pinning only holds if
//     the transport dials the target itself: the panel
//     transports clone http.DefaultTransport and so inherit
//     ProxyFromEnvironment, and with HTTP_PROXY or HTTPS_PROXY
//     in the process environment the transport would dial the
//     PROXY's address instead (the guard would validate and
//     pin that) and hand the target to the proxy, which
//     resolves it unvalidated and unpinned. Member transports
//     therefore clear Proxy outright (security gate round 3,
//     finding 1).
//
// The guard mode rides on the resolved route (runProvider):
// route resolution already judged the account, and the mode is
// that judgment carried to the transport. Privileged accounts
// (site owners and admins) keep their operator endpoints: the
// save and dispatch guards already decided those endpoints are
// allowed for them, so their transport stays plain apart from
// the redirect hop cap. The server route is operator
// configuration and stays unguarded.
//
// The guard's own limits are configuration, never compiled
// constants (security gate round 2, 2026-12-04): the redirect
// hop cap is ProviderMaxRedirects and the guarded dial's bound
// is ProviderDialTimeoutSec in internal/config, carried here
// as providerGuardLimits. Every refusal the guard makes emits
// its reason on the diag channel at the refusal point
// (provider_redirect_refused, provider_redirect_cap_refused,
// provider_dial_refused), not only inside the run-level error
// that later wraps it.

import (
	"context"
	"errors"
	"fmt"
	"net"
	"net/http"
	"time"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/fetchguard"
)

// providerGuardMode says how one run's provider route may
// reach the network. Route resolution stamps it; the zero
// value is the unguarded server route.
type providerGuardMode int

const (
	// guardModeNone: the server route. Operator-configured;
	// the client keeps its package panel transport and the
	// default redirect behavior.
	guardModeNone providerGuardMode = iota
	// guardModePrivileged: a privileged account's profile
	// route. Private operator endpoints stay allowed, exactly
	// as the endpoint guard decided; only the redirect hop cap
	// applies.
	guardModePrivileged
	// guardModeMember: a member account's profile route. Every
	// redirect hop is re-validated through fetchguard and
	// every dial resolves and validates through the guarded
	// DialContext before it connects.
	guardModeMember
)

// providerGuardLimits carries the transport guard's two
// configured limits from the app config to the guard, so the
// guard module itself holds no limit values.
type providerGuardLimits struct {
	maxRedirects int
	dialTimeout  time.Duration
}

// guardLimitsFromConfig reads the transport guard's limits
// from the app config: the redirect hop cap and the guarded
// dial's timeout.
func guardLimitsFromConfig(cfg config.Config) providerGuardLimits {
	return providerGuardLimits{
		maxRedirects: cfg.ProviderMaxRedirects,
		dialTimeout:  cfg.ProviderDialTimeout(),
	}
}

// providerDispatchGuard returns the fetchguard Guard dispatch
// validation runs under: the endpoint guard's resolver seam,
// so tests steer check time and dial time alike.
func providerDispatchGuard() fetchguard.Guard {
	return fetchguard.Guard{Resolver: providerEndpointResolver}
}

// providerRedirectPolicy is the CheckRedirect policy for one
// dispatch client under its route's guard mode. A nil policy
// (the server route) leaves net/http's default in force. For
// guarded modes the hop count is capped at the configured
// ProviderMaxRedirects; for member routes each hop is
// validated through the guard before it is followed. Every
// refusal is named on the diag channel at the refusal point.
func providerRedirectPolicy(mode providerGuardMode, g fetchguard.Guard, log *diag.Logger, maxRedirects int) func(*http.Request, []*http.Request) error {
	if mode == guardModeNone {
		return nil
	}
	return func(next *http.Request, via []*http.Request) error {
		if len(via) >= maxRedirects {
			if log != nil {
				log.Refuse("provider", "provider_redirect_cap_refused", "provider redirect refused: the configured redirect hop cap is reached", "url", next.URL.String(), "cap", maxRedirects)
			}
			return guardRefusal(ProviderEndpointMessage, nil, "provider endpoint guard: redirect cap of %d exceeded", maxRedirects)
		}
		if mode == guardModePrivileged {
			// The account's privilege is the guard's decision
			// for this account: its hops are allowed as its
			// endpoint was.
			return nil
		}
		if err := g.ValidateTarget(next.Context(), next.URL.String()); err != nil {
			if log != nil {
				log.Refuse("provider", "provider_redirect_refused", "provider redirect hop refused by the endpoint guard", "url", next.URL.String(), "error", err.Error())
			}
			reason := ProviderEndpointMessage
			var unresolved *fetchguard.UnresolvedError
			if errors.As(err, &unresolved) {
				reason = providerUnresolvedMessage
			}
			return guardRefusal(reason, err, "provider endpoint guard: redirect to %s refused: %v", next.URL.String(), err)
		}
		return nil
	}
}

// rawDialFunc is the raw network dial the guarded DialContext
// validates in front of: a net.Dialer's DialContext in
// production, a recorder in tests.
type rawDialFunc func(ctx context.Context, network, addr string) (net.Conn, error)

// guardedProviderDialContext is the DialContext member routes
// dial through. It splits the address, resolves the host
// through the guard's resolver (never the system resolver at
// dial time), refuses unless every answer is a public address
// under fetchguard's policy, and dials the validated addresses
// in order until one connects (the fallback the default
// dialer gives a hostname, kept over the validated set only).
// The transport keeps the URL's hostname for TLS
// server name indication and the Host header, so pinning the
// dialed address does not change what the server sees. A
// literal address is checked directly. Hosts admitted through
// the guard's AllowHosts seam (a test-only admission, never
// populated by a production path) dial as addressed. The one
// dial is bounded by the configured ProviderDialTimeoutSec,
// applied as a deadline on the dial context
// (guardedDialContextWith), which for the IP-literal
// addresses this guard dials bounds the connect exactly as a
// timeout dialer would.
func guardedProviderDialContext(g fetchguard.Guard, log *diag.Logger, timeout time.Duration) func(ctx context.Context, network, addr string) (net.Conn, error) {
	dialer := &net.Dialer{}
	return guardedDialContextWith(g, dialer.DialContext, log, timeout)
}

// guardedDialContextWith is guardedProviderDialContext over a
// caller-supplied raw dial, so tests can record the address
// the validated dial actually connects to. Every refusal
// emits provider_dial_refused with its reason before the
// error returns. A positive timeout bounds the whole dial,
// validated-address walk included, as a deadline on the dial
// context: the bound lives on the context rather than inside
// the raw dialer so it holds whichever raw dial sits behind
// the seam, and so its effect is exercisable in tests
// (security gate round 3, finding 6: with the bound inside a
// net.Dialer, no test could observe it, and zeroing it passed
// the suite). Zero means no deadline, the raw dial's own
// behavior.
func guardedDialContextWith(g fetchguard.Guard, rawDial rawDialFunc, log *diag.Logger, timeout time.Duration) func(ctx context.Context, network, addr string) (net.Conn, error) {
	resolver := g.Resolver
	if resolver == nil {
		resolver = fetchguard.DefaultResolver
	}
	return func(ctx context.Context, network, addr string) (net.Conn, error) {
		if timeout > 0 {
			var cancel context.CancelFunc
			ctx, cancel = context.WithTimeout(ctx, timeout)
			defer cancel()
		}
		refuse := func(reason string, cause error, format string, args ...any) (net.Conn, error) {
			err := guardRefusal(reason, cause, format, args...)
			if log != nil {
				log.Refuse("provider", "provider_dial_refused", "provider dial refused by the endpoint guard", "address", addr, "error", err.Error())
			}
			return nil, err
		}
		host, port, err := net.SplitHostPort(addr)
		if err != nil {
			return refuse(ProviderEndpointMessage, err, "provider endpoint guard: dial %s: %v", addr, err)
		}
		if g.AllowHosts[host] {
			return rawDial(ctx, network, addr)
		}
		if ip := net.ParseIP(host); ip != nil {
			if !fetchguard.IsPublicIP(ip) {
				return refuse(ProviderEndpointMessage, nil, "provider endpoint guard: dial to %s refused: not a public address", host)
			}
			return rawDial(ctx, network, addr)
		}
		ips, err := resolver(ctx, host)
		if err != nil {
			return refuse(providerUnresolvedMessage, err, "provider endpoint guard: dial to %s refused: the name did not resolve at dial time: %v", host, err)
		}
		if len(ips) == 0 {
			return refuse(providerUnresolvedMessage, nil, "provider endpoint guard: dial to %s refused: the name resolved to no addresses at dial time", host)
		}
		for _, ip := range ips {
			if !fetchguard.IsPublicIP(ip) {
				return refuse(ProviderEndpointMessage, nil, "provider endpoint guard: dial to %s refused: the name resolved to a non-public address at dial time", host)
			}
		}
		// Every answer is validated; walk them in order until
		// one connects, so one dead A or AAAA record does not
		// fail the call the way dialing only the first answer
		// did (security gate round 2, finding 7). The
		// all-must-be-public rule above is unchanged: fallback
		// never reaches an unvalidated address.
		var lastErr error
		for _, ip := range ips {
			conn, err := rawDial(ctx, network, net.JoinHostPort(ip.String(), port))
			if err == nil {
				return conn, nil
			}
			lastErr = err
			if ctx.Err() != nil {
				break
			}
		}
		return nil, fmt.Errorf("provider endpoint guard: dial to %s failed on every validated address: %w", host, lastErr)
	}
}

// providerTransportFor returns the transport a dispatch
// client rides under its route's mode: for member routes, a
// clone of the package panel transport whose dials run
// through the guarded DialContext and which never rides a
// proxy (a proxied dial would hand the target's resolution
// to the proxy and silently void the pinning; see the file
// header); every other mode rides the transport the client
// was built with.
func providerTransportFor(base http.RoundTripper, mode providerGuardMode, g fetchguard.Guard, log *diag.Logger, limits providerGuardLimits) http.RoundTripper {
	if mode != guardModeMember {
		return base
	}
	tr, ok := base.(*http.Transport)
	if !ok || tr == nil {
		return base
	}
	clone := tr.Clone()
	clone.Proxy = nil
	clone.DialContext = guardedProviderDialContext(g, log, limits.dialTimeout)
	return clone
}

// providerUnresolvedMessage is the failure-reason sentence
// for a member call that stopped because the provider address
// did not resolve at dial time. It names the actual cause,
// which the generic panel sentence never does.
const providerUnresolvedMessage = "This run stopped because the provider address on the account did not resolve when the call was placed: its name could not be found. Nothing was scored; check the saved provider address and try again."

// providerGuardRefusal is the typed error every call-time
// refusal of this guard returns: the guarded dial's refusals
// (non-public literal, non-public answer, unresolved name,
// empty resolution, malformed address) and the redirect
// policy's refusals (hop validation, hop cap). It carries the
// authored failure-reason sentence the run should store for
// this refusal, chosen at the refusal point where the shape
// is known, so the panel-stage classifier only has to find
// the type in the error chain, never guess from text. The
// message wording is unchanged from the plain errors these
// refusals used to be: the diag channel, the logs, and the
// client-visible call error read exactly as before.
//
// The type is what makes the classification sound (security
// gate round 5, finding 1). The round-4 classifier matched
// substrings (the guard prefix plus a refusal marker) in the
// aggregate panel error, and that was wrong in both
// directions: two of the guard's own texts (the redirect cap
// and the dial's malformed-address refusal) carry no marker,
// so those refusals still stored the generic panel sentence;
// and the mimo client puts the endpoint's raw response body
// into its error text, so a member endpoint could answer
// non-2xx with a body containing both markers and trip the
// guard branch on its own run, storing an authored guard
// sentence for a failure that was never a guard refusal. A
// typed error cannot be forged by endpoint text and cannot
// be missed for want of a marker.
type providerGuardRefusal struct {
	reason string // the authored failure-reason sentence for this refusal shape
	msg    string // the refusal text, worded as the guard has always worded it
	err    error  // the wrapped cause, when the refusal has one
}

func (e *providerGuardRefusal) Error() string { return e.msg }

// Unwrap returns the refusal's cause, so the chain keeps the
// underlying resolver or validation error for the other
// classifiers that read causes (timeouts above all).
func (e *providerGuardRefusal) Unwrap() error { return e.err }

// guardRefusal builds one typed guard refusal: the authored
// reason for its shape, the refusal text formatted as the
// guard has always worded it, and the cause it wraps.
func guardRefusal(reason string, cause error, format string, args ...any) *providerGuardRefusal {
	return &providerGuardRefusal{reason: reason, msg: fmt.Sprintf(format, args...), err: cause}
}

// providerGuardCallReason classifies a panel-stage error that
// is one of this guard's own call-time refusals and returns
// the failure reason the run should carry for it. The boolean
// is false for any other error, including an error whose TEXT
// merely contains the guard's wording: only the typed refusal
// classifies. These refusals surface at the panel stage, not
// the provider stage: route resolution already let the route
// through (an unresolved name defers to the dial by design,
// and a name public at check time can still answer private at
// dial time), so the dispatch-time refusal this module
// returns is the only record of why the calls stopped, and
// the generic panel sentence ("running it again usually
// works") is deterministically wrong for the non-public
// shapes: the guard re-refuses the same saved profile at
// every dispatch and every dial until the profile itself
// changes (security gate round 4, finding 1). The non-public
// dial and redirect refusals therefore carry the endpoint
// guard's own message, the same words the save door and the
// dispatch refusal use; the unresolved shapes carry the
// resolve sentence above.
func providerGuardCallReason(err error) (string, bool) {
	var refusal *providerGuardRefusal
	if !errors.As(err, &refusal) {
		return "", false
	}
	return refusal.reason, true
}

// guardedProviderClient returns the dispatch client for one
// route: the freshly built client carrying its package panel
// transport, wrapped with the transport guard for the route's
// mode. Unguarded routes get the client back untouched.
func guardedProviderClient(client *http.Client, mode providerGuardMode, g fetchguard.Guard, log *diag.Logger, limits providerGuardLimits) *http.Client {
	if client == nil || mode == guardModeNone {
		return client
	}
	out := *client
	out.Transport = providerTransportFor(client.Transport, mode, g, log, limits)
	out.CheckRedirect = providerRedirectPolicy(mode, g, log, limits.maxRedirects)
	return &out
}
