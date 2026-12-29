package runexec

// Provider endpoint SSRF guard (security fix, 2026-12-04).
//
// A saved provider profile names an endpoint the SERVER calls
// with the account's key at panel dispatch. Signup is open and
// auto-approved, so without a guard any stranger could point
// that call at the host's own loopback services, the LAN, or a
// cloud metadata address and use the workbench as the request
// origin. The guard applies the project's one SSRF policy
// (internal/fetchguard: public addresses only) to every
// non-catalog endpoint, at save time and again at dispatch time
// (a profile stored before this guard, or by an account whose
// privilege later changed, is rechecked before any call rides
// it).
//
// Three exemptions, all deliberate:
//   - The catalog default endpoint: the vendor's published
//     address, reached by leaving base_url empty or naming the
//     default itself. It is the provider's own public endpoint
//     by construction, not a user-chosen target.
//   - Privileged accounts: the site owners (the privileged
//     email list) and admins. Operator endpoints, a judge model
//     on the LAN or the tailnet above all, are private addresses
//     by design, and they belong to those accounts. This is the
//     admin allowlist for operator endpoints.
//   - Bedrock profiles: a bedrock profile's base_url is never
//     dialed, because the client builds its endpoint from the
//     region packed in the key and ignores the profile's
//     address entirely. There is no user-chosen target for the
//     guard to judge; the route's real endpoint is judged at
//     dispatch by the region check on the key
//     (checkBedrockRouteKey).
//
// Every refusal lands on the diag channel with its reason; the
// caller-facing message stays plain and carries no resolution
// detail.

import (
	"context"

	"criticworkbench/internal/acctdoors"
	"criticworkbench/internal/auth"
	"criticworkbench/internal/bedrock"
	"criticworkbench/internal/fetchguard"
	"criticworkbench/internal/provider"
)

// providerEndpointResolver is the DNS seam for the guard, so
// tests resolve fake names without touching real DNS. It is the
// fetchguard default in production.
var providerEndpointResolver = fetchguard.DefaultResolver

// ProviderEndpointMessage is the one refusal text both the save
// surface and the run failure carry. It must stay under 180
// characters: the dashboard client's _throwForStatus discards a
// plainer 400 body longer than that and substitutes a generic
// rejection, so a longer message would never reach the member
// it is written for (security gate round 2, finding 3). A test
// pins the length.
const ProviderEndpointMessage = "that provider address cannot be used on a member account: member endpoints must be public addresses. Owners and admins may use private addresses for operator endpoints."

// providerAccountMessage is the refusal text a run carries
// when its account cannot be read back for the dispatch
// guard. That failure is internal, not a property of the
// member's endpoint, so it must not borrow
// ProviderEndpointMessage: since the provider stage learned
// to pass authored refusals through verbatim (security gate
// round 3), the borrowed text would blame the member's
// endpoint for an account-read failure on the run page and in
// the failure email (security gate round 4, finding 2).
const providerAccountMessage = "this run could not start because its account could not be read back to check its provider route. Nothing was scored."

// providerEndpointPrivileged reports whether the account may
// name non-public provider endpoints: the site owners and the
// admins.
func providerEndpointPrivileged(user auth.User) bool {
	return auth.IsAdmin(user) || acctdoors.SiteRoleFor(user.Email) == acctdoors.SiteRoleOwner
}

// providerEndpointGuarded reports whether the profile's
// effective endpoint is subject to the guard: a real endpoint
// that is not the provider's catalog default.
func providerEndpointGuarded(p provider.Profile) (string, bool) {
	endpoint := p.Endpoint()
	if endpoint == "" {
		return "", false
	}
	if entry, ok := p.Entry(); ok && entry.DefaultBaseURL != "" && endpoint == entry.DefaultBaseURL {
		return "", false
	}
	return endpoint, true
}

// authUserForGuard resolves the run's account for the guard. A
// missing auth store reads as an error, so the caller fails
// closed instead of panicking on a partially wired app.
func (e *Engine) authUserForGuard(userID string) (auth.User, error) {
	if e.h().Auth() == nil {
		return auth.User{}, auth.ErrUserNotFound
	}
	return e.h().Auth().GetUser(userID)
}

// CheckProviderEndpoint applies the guard for one account and
// profile. A non-empty return is the refusal reason (the guard's
// own detail, for the diag channel); the boolean reports whether
// the endpoint was refused. Privileged accounts and catalog
// endpoints are never refused, and neither are bedrock profiles:
// their base_url is not an address any call dials (see
// CheckProviderEndpointErr).
func CheckProviderEndpoint(ctx context.Context, user auth.User, p provider.Profile) (string, bool) {
	err, refused := CheckProviderEndpointErr(ctx, user, p)
	if refused {
		return err.Error(), true
	}
	return "", false
}

// CheckProviderEndpointErr is CheckProviderEndpoint returning
// the guard's error itself, so a caller that must tell one
// refusal cause from another can classify it: the dispatch
// door tells a name that did not resolve
// (fetchguard.UnresolvedError, not evidence about the address)
// from an address that resolved non-public (a true refusal).
func CheckProviderEndpointErr(ctx context.Context, user auth.User, p provider.Profile) (error, bool) {
	if p.Shape() == provider.ShapeBedrock {
		// A bedrock profile's base_url is never dialed: the
		// client builds its endpoint from the region packed
		// in the key and ignores the profile's address
		// entirely (newProviderClient's bedrock case never
		// passes the route endpoint; internal/provider's
		// Validate notes the same). Judging that address here
		// refused member bedrock profiles for an address no
		// call touches, at save and again at dispatch, where
		// base saved them and their runs dispatched on the
		// region-built host (security gate round 7, finding
		// 2). The route's real endpoint is judged at dispatch
		// by checkBedrockRouteKey, on the key.
		return nil, false
	}
	endpoint, guarded := providerEndpointGuarded(p)
	if !guarded || providerEndpointPrivileged(user) {
		return nil, false
	}
	if err := (fetchguard.Guard{Resolver: providerEndpointResolver}).ValidateTarget(ctx, endpoint); err != nil {
		return err, true
	}
	return nil, false
}

// bedrockKeyMessage is the refusal text a run carries when the
// account's saved bedrock key cannot be used.
const bedrockKeyMessage = "the saved Bedrock key cannot be used: its region is not a valid AWS region. Save the provider profile again with a key packed as accessKeyID|secretAccessKey|region, with a real AWS region such as us-east-1."

// checkBedrockRouteKey validates the key a bedrock route will
// dial with (security gate round, 2026-12-04). A bedrock route
// never dials the profile's base_url: the client builds its
// host from the region packed in the key, so the endpoint
// guard above validates an address no call ever touches. The
// bedrock package refuses any region outside the AWS region
// shape at credential parse, which is what keeps a hostile
// region from steering the endpoint host; this check surfaces
// that refusal at route resolution, and bedrock.EndpointForKey
// names the effective endpoint the route will dial. The
// return mirrors CheckProviderEndpoint: the reason and whether
// the key was refused.
func checkBedrockRouteKey(apiKey string) (string, bool) {
	if _, err := bedrock.EndpointForKey(apiKey); err != nil {
		return err.Error(), true
	}
	return "", false
}
