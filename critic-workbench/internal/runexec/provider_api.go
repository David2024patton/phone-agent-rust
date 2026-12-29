package runexec

// provider_api.go serves the per-user model provider settings
// (provider choice, 2026-11-09, David's order after the MiMo
// Token Plan window ran dry): an account can run its critics
// through its own provider instead of the server's MiMo route.
//
//	GET /api/me/provider   the caller's profile + whether a key is stored
//	PUT /api/me/provider   save the profile; optionally set or clear the key
//
// The profile (provider, base URL, model, sequential) is not a
// secret and is stored as a plain JSON record. The API key is a
// secret: it goes through internal/secrets under the user's own
// scope, is never returned by any read, and is only ever read at
// panel dispatch time by providerProfileFor. Resolution rules:
//
//   - No saved profile, or provider "server": the run rides the
//     server route exactly as before provider choice existed.
//   - A saved provider profile: the run's critics call that
//     provider with the account's own stored key (no key is
//     needed for a local model server, which usually has none).
//   - Sequential: the run's critics go one at a time.

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"time"

	"criticworkbench/internal/anthropic"
	"criticworkbench/internal/auth"
	"criticworkbench/internal/bedrock"
	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/fetchguard"
	"criticworkbench/internal/google"
	"criticworkbench/internal/judgeroute"
	"criticworkbench/internal/mimo"
	"criticworkbench/internal/provider"
	"criticworkbench/internal/secrets"
	"criticworkbench/internal/settingsdoors"
	"criticworkbench/internal/surrealdb"
)

// providerProfileKey is the ccw_setting key name a user's
// provider profile record lives under, in their own scope.
const providerProfileKey = "provider_profile"

// providerRecords is the record store provider profiles persist
// through, wired once at boot by AttachProviderProfiles. It is
// the same SurrealDB the secrets store uses, and profiles share
// its table under their own key name. Nil means no database is
// configured, so profiles cannot persist and the endpoints
// refuse plainly.
var providerRecords secrets.RecordStore

// AttachProviderProfiles builds the profile record store over
// the workbench SurrealDB, mirroring attachSecrets: no database
// configured leaves the store nil and says so once.
func AttachProviderProfiles(cfg config.Config, log *diag.Logger) {
	if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
		log.Warn("workbench", "provider_profiles_off", "no workbench database configured; provider settings are unavailable")
		return
	}
	client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
	if err != nil {
		log.Error("workbench", "provider_profiles_unavailable", "workbench database configured but the client could not be built; provider settings are unavailable", "error", err.Error())
		return
	}
	providerRecords = client
	log.Verdict("workbench", "provider_profiles_on", "per-user provider settings storage is configured")
}

// providerProfileID is the record key of one user's profile.
func providerProfileID(userID string) string {
	return userID + "--" + providerProfileKey
}

// LoadProviderProfile reads the user's saved profile. The
// boolean reports whether one is saved at all: no saved profile
// and provider "server" both mean the server route, but only a
// saved profile can carry the sequential choice, so dispatch
// needs to tell them apart. A record that fails to decode is
// logged and read as unsaved rather than served broken.
func (e *Engine) LoadProviderProfile(ctx context.Context, userID string) (provider.Profile, bool) {
	if userID == "" || providerRecords == nil {
		return provider.Profile{}, false
	}
	raw, found, err := providerRecords.Get(ctx, secrets.Table, providerProfileID(userID))
	if err != nil {
		e.log.Error("settings", "provider_profile_read_failed", "reading a provider profile failed", "user_id", userID, "error", err.Error())
		return provider.Profile{}, false
	}
	if !found {
		return provider.Profile{}, false
	}
	var rec secrets.RecordShape
	if err := json.Unmarshal(raw, &rec); err != nil || rec.Value == "" {
		e.log.Error("settings", "provider_profile_decode_failed", "a stored provider profile did not decode; treating the account as unsaved", "user_id", userID)
		return provider.Profile{}, false
	}
	var p provider.Profile
	if err := json.Unmarshal([]byte(rec.Value), &p); err != nil {
		e.log.Error("settings", "provider_profile_decode_failed", "a stored provider profile did not decode; treating the account as unsaved", "user_id", userID)
		return provider.Profile{}, false
	}
	p.Normalize()
	if err := p.Validate(); err != nil {
		e.log.Error("settings", "provider_profile_invalid", "a stored provider profile no longer validates; treating the account as unsaved", "user_id", userID, "error", err.Error())
		return provider.Profile{}, false
	}
	return p, true
}

// SaveProviderProfile validates and stores the user's profile.
// The endpoint guard (provider_endpoint_guard.go) runs here as
// well as in the PUT handler, so no save path can store a
// profile this account could never dispatch.
func (e *Engine) SaveProviderProfile(ctx context.Context, user auth.User, p provider.Profile) error {
	if providerRecords == nil {
		return errors.New("provider settings storage is not configured on this server")
	}
	p.Normalize()
	if err := p.Validate(); err != nil {
		return err
	}
	// The guard judges the account as stored, not as the
	// caller describes it: when the auth store knows the
	// account, its record decides privilege, so a caller
	// passing a partially filled (or flattering) User value
	// cannot widen its own endpoint rights.
	guardUser := user
	if e.h().Auth() != nil {
		if stored, gerr := e.h().Auth().GetUser(user.ID); gerr == nil {
			guardUser = stored
		}
	}
	if reason, refused := CheckProviderEndpoint(ctx, guardUser, p); refused {
		e.log.Refuse("settings", "provider_endpoint_refused", "provider profile save refused by the endpoint guard", "user_id", user.ID, "provider", p.Provider, "reason", reason)
		return errors.New(ProviderEndpointMessage)
	}
	body, err := json.Marshal(p)
	if err != nil {
		return fmt.Errorf("encode provider profile: %w", err)
	}
	id := providerProfileID(user.ID)
	rec := secrets.RecordShape{
		ID: id, Scope: user.ID, Key: providerProfileKey,
		Value: string(body), UpdatedBy: user.ID, UpdatedAt: time.Now().UTC(),
		FormatVersion: 1,
	}
	return providerRecords.Put(ctx, secrets.Table, id, rec)
}

// providerKeyFor reads the API key the user stored for their
// provider, from their own scope only. The boolean reports
// whether one is stored.
func (e *Engine) providerKeyFor(ctx context.Context, userID string) (string, bool) {
	if userID == "" || settingsdoors.Store() == nil || !settingsdoors.Store().Configured() {
		return "", false
	}
	v, found, err := settingsdoors.Store().Get(ctx, userID, secrets.KeyProviderAPIKey)
	if err != nil {
		e.log.Error("settings", "provider_key_read_failed", "reading a stored provider key failed", "user_id", userID, "error", err.Error())
		return "", false
	}
	if found && v != "" {
		return v, true
	}
	return "", false
}

// ProviderKeySet reports whether the user has a provider key
// stored, without reading its value into a response path.
func (e *Engine) ProviderKeySet(ctx context.Context, userID string) bool {
	if userID == "" || settingsdoors.Store() == nil || !settingsdoors.Store().Configured() {
		return false
	}
	set, err := settingsdoors.Store().IsSet(ctx, userID, secrets.KeyProviderAPIKey)
	if err != nil {
		e.log.Error("settings", "provider_key_state_failed", "reading provider key state failed", "user_id", userID, "error", err.Error())
		return false
	}
	return set
}

// settingsdoors.ProviderProfileView is the wire shape of both provider
// endpoints: the profile fields plus key_set. The key itself is
// never in it, in whole or in part.
type runProvider struct {
	name       string         // the provider name stamped on the run record
	endpoint   string         // client base URL ("" keeps the server route)
	model      string         // profile model override ("" keeps the run's model)
	apiKey     string         // the account's key ("" when the route needs none)
	shape      provider.Shape // the catalog wire shape newProviderClient routes on
	anthropic  bool           // true when the shape is Anthropic (endpoint fallback checks read it)
	sequential bool           // critics run one at a time
	// refusal, when non-empty, is the plain reason this route
	// must not dispatch: the endpoint guard refused the saved
	// profile's endpoint for the run's account at dispatch time
	// (provider_endpoint_guard.go). Panel start fails the run
	// with it instead of calling the endpoint.
	refusal string
	// guardMode is the dispatch transport guard this route
	// rides under (provider_transport_guard.go), stamped at
	// resolution from the same account judgment the endpoint
	// guard made: member profile routes validate every
	// redirect hop and dial, privileged profile routes keep
	// operator endpoints reachable, and the server route (the
	// zero value) is unguarded.
	guardMode providerGuardMode
	// judgeRoute is the judge route switch position this
	// route resolved through (judge route switch,
	// 2026-11-14). It is set only on the server route, which
	// the switch defines; an account-profile route leaves it
	// empty. Dispatch reads it to build the server client
	// from the position's endpoint and key, and the run
	// record is stamped with it beside the provider stamp.
	judgeRoute judgeroute.Route
	// keySource names where a server route's key came from
	// (the position's own key, the legacy pair, none), for
	// diag lines. Never a value.
	keySource string
}

// resolveRunProvider resolves the account's provider route for
// one run about to start. userID is the run creator's ID, which
// the finish-panel resume does not carry; an empty userID, no
// saved profile, or provider "server" all resolve to the server
// route, named "server". Since the judge route switch
// (2026-11-14) the server route itself resolves through the
// switch position in force (resolveServerRoute), which is also
// what a resume with no account ID rides, matching the
// pre-choice behavior of judging on the server's route. A
// profile naming a hosted provider with no stored key still
// resolves to that provider: the panel then fails plainly at
// dispatch instead of silently spending the server's key on
// the account's chosen provider.
func (e *Engine) resolveRunProvider(ctx context.Context, userID string) runProvider {
	out := e.resolveServerRoute(ctx)
	if userID == "" {
		return out
	}
	p, saved := e.LoadProviderProfile(ctx, userID)
	if !saved || p.Provider == provider.Server {
		if saved && p.Sequential {
			out.sequential = true
		}
		return out
	}
	// The profile path starts from a clean route: nothing of
	// the server route (its key above all, and its switch
	// position) may leak into the account's own route. The
	// account's key is then read from its own scope only.
	out = runProvider{}
	out.name = p.Provider
	out.endpoint = p.Endpoint()
	out.model = p.Model
	out.sequential = p.Sequential
	out.shape = p.Shape()
	out.anthropic = out.shape == provider.ShapeAnthropic
	if key, ok := e.providerKeyFor(ctx, userID); ok {
		out.apiKey = key
	}
	// Dispatch-time endpoint guard (provider_endpoint_guard.go):
	// the save path refuses a guarded endpoint for a member, but
	// a profile stored before the guard existed, or by an
	// account whose privilege has since changed, is rechecked
	// here before any call rides it. A refusal fails the run
	// plainly at panel start (the caller reads route.refusal);
	// an account the store cannot resolve fails closed the same
	// way, since the guard cannot prove who the endpoint serves.
	if user, uerr := e.authUserForGuard(userID); uerr != nil {
		out.refusal = providerAccountMessage
		e.log.Refuse("provider", "provider_endpoint_refused", "run provider route refused: the run account could not be resolved for the endpoint guard", "user_id", userID, "provider", p.Provider)
	} else {
		// The transport guard mode is the same judgment,
		// carried to the clients built from this route
		// (provider_transport_guard.go).
		if providerEndpointPrivileged(user) {
			out.guardMode = guardModePrivileged
		} else {
			out.guardMode = guardModeMember
		}
		if err, refused := CheckProviderEndpointErr(ctx, user, p); refused {
			var unresolved *fetchguard.UnresolvedError
			if errors.As(err, &unresolved) {
				// A name that does not resolve right now is
				// NOT refused at this door (security gate
				// round 3, finding 4): a resolution failure
				// is no evidence about the address, and
				// stamping the endpoint refusal here failed
				// the run terminally over a resolver hiccup
				// while blaming the member's address. The
				// call proceeds, and the guarded dial judges
				// it at connect time: it re-resolves, refuses
				// every non-public answer, and a name that
				// still does not resolve fails that call with
				// its own dial error. The deferral is named
				// on the diag channel, never silent.
				e.log.Warn("provider", "provider_endpoint_unresolved", "run provider endpoint name did not resolve at dispatch; the guarded dial judges the call at connect time", "user_id", userID, "provider", p.Provider, "reason", err.Error())
			} else {
				out.refusal = ProviderEndpointMessage
				e.log.Refuse("provider", "provider_endpoint_refused", "run provider route refused by the endpoint guard", "user_id", userID, "provider", p.Provider, "reason", err.Error())
			}
		}
	}
	// A bedrock route's real endpoint rides in its key, not in
	// the profile, so it gets its own dispatch check
	// (checkBedrockRouteKey in provider_endpoint_guard.go). A
	// keyless bedrock profile keeps the standing behavior: the
	// panel fails plainly at dispatch on the client parse.
	if out.shape == provider.ShapeBedrock && out.apiKey != "" && out.refusal == "" {
		if reason, refused := checkBedrockRouteKey(out.apiKey); refused {
			out.refusal = bedrockKeyMessage
			e.log.Refuse("provider", "provider_bedrock_key_refused", "run provider route refused: the saved bedrock key does not parse to a valid AWS region", "user_id", userID, "provider", p.Provider, "reason", reason)
		}
	}
	return out
}

// creationStamps resolves the route a new run will judge
// under, for stamping on the run record at creation (data
// integrity lane item 1, Critic 3, 2026-12-06). Before the
// lane, a run record carried only the configured model name
// from creation and gained its Provider and JudgeRoute stamps
// at panel start, so a record read before (or without) a panel
// start named the wrong model entirely: the 2026-12-04 failed
// local panel was first read as a MiMo Pro run from its
// record. The stamp is the creation-time resolution: the
// account's provider (or the server route), the switch
// position for a server-route run, and the route's own model
// where the route names one (a profile's model, the local
// position's model), else the run's resolved panel model.
// Panel start re-resolves and corrects the stamps when routing
// changed in between, and a route that refuses at creation (a
// guarded endpoint) does not block creation: panel start
// refuses the run with the same refusal, as before.
func (e *Engine) creationStamps(ctx context.Context, userID, fallbackModel string) (providerName, judgeRoute, model string) {
	route := e.resolveRunProvider(ctx, userID)
	model = fallbackModel
	if route.model != "" {
		model = route.model
	}
	return route.name, string(route.judgeRoute), model
}

// NoteServerRouteFallback emits one diag line when a run is
// about to judge on the server route while its owner's account
// holds a saved non-server provider profile the run could not
// resolve (TODO T-H.25). That shape arises exactly when the
// start path carried no account ID: before the fix, every
// MCP-started run; still today, a finish-panel resume, whose
// path carries the owner slug but no account. A run that DID
// carry an ID either resolved its profile or honestly has none
// to fall back from, so the note stays silent for it, and for
// accounts that saved nothing or chose the server route
// themselves. The line names the fallback and the profile's
// provider name only: no key values, no profile contents
// beyond that. The account behind the slug is the auth store's
// owner lookup; the line is a diagnostic, never a decision, so
// a slug shared by several accounts reads whichever account
// that lookup returns.
func (e *Engine) NoteServerRouteFallback(ctx context.Context, owner, userID string) {
	if owner == "" || userID != "" || e.h().Auth() == nil {
		return
	}
	user, err := e.h().Auth().UserByOwner(auth.Owner(owner))
	if err != nil {
		return
	}
	p, saved := e.LoadProviderProfile(ctx, user.ID)
	if !saved || p.Provider == provider.Server {
		return
	}
	e.log.Warn("provider", "provider_route_fallback", "run judges on the server route, but the account holds a saved provider profile this start path did not resolve", "owner", owner, "profile_provider", p.Provider)
}

// azureAPIVersion is the api-version query value Azure OpenAI
// requires on every request. It is pinned here the way the
// Anthropic client pins its version header: the wire shape
// this build speaks, in one auditable place.
const azureAPIVersion = "2024-10-21"

// copilotIntegrationID is the Copilot-Integration-Id header
// value GitHub's Copilot API requires; without it the API
// refuses the request. This value is the one GitHub accepts
// for both OAuth tokens and personal access tokens (per
// Docker's Copilot provider documentation, 2026-11-09).
const copilotIntegrationID = "copilot-developer-cli"

// newProviderClient builds the chat client for one provider
// route at the given model, routed by the catalog shape of
// the account's provider:
//
//	openai     the mimo client at the profile endpoint
//	anthropic  the Anthropic Messages client
//	google     the Gemini generateContent client
//	bedrock    the Bedrock Converse client (the endpoint is
//	           built from the region packed in the key; the
//	           route endpoint plays no part)
//	azure      the mimo client with Azure's auth shape: the
//	           key in an api-key header instead of a Bearer
//	           token, plus the api-version query
//
// Every client rides its package's panel transport (one
// pooled connection never serves two critics, per the T-H.17
// lesson), wrapped with the route's dispatch transport guard
// (provider_transport_guard.go): a member profile route's
// client re-validates every redirect hop through the endpoint
// guard instead of following hops blind. A nil Temperature on
// the returned client leaves the provider default in force;
// the caller sets the lock. The logger receives the guard's
// refusal lines; it may be nil in tests that do not read them.
// The limits carry the transport guard's configured bounds
// from the caller's app config (guardLimitsFromConfig).
func newProviderClient(route runProvider, model string, timeout time.Duration, log *diag.Logger, limits providerGuardLimits) mimo.API {
	shape := route.shape
	if shape == "" && route.anthropic {
		// Routes built before the shape field existed carry
		// only the Anthropic flag; honor it.
		shape = provider.ShapeAnthropic
	}
	guard := providerDispatchGuard()
	switch shape {
	case provider.ShapeAnthropic:
		c := anthropic.NewClient(route.endpoint, route.apiKey, model)
		c.HTTPClient = guardedProviderClient(&http.Client{Timeout: timeout, Transport: anthropic.PanelTransport()}, route.guardMode, guard, log, limits)
		return c
	case provider.ShapeGoogle:
		c := google.NewClient(route.endpoint, route.apiKey, model)
		c.HTTPClient = guardedProviderClient(&http.Client{Timeout: timeout, Transport: google.PanelTransport()}, route.guardMode, guard, log, limits)
		return c
	case provider.ShapeBedrock:
		c := bedrock.NewClient(route.apiKey, model)
		c.HTTPClient = guardedProviderClient(&http.Client{Timeout: timeout, Transport: bedrock.PanelTransport()}, route.guardMode, guard, log, limits)
		return c
	case provider.ShapeAzure:
		c := mimo.NewClient(route.endpoint, route.apiKey, model)
		c.HTTPClient = guardedProviderClient(&http.Client{Timeout: timeout, Transport: mimo.PanelTransport()}, route.guardMode, guard, log, limits)
		c.SkipBearerAuth = true
		if route.apiKey != "" {
			c.ExtraHeaders = map[string]string{"api-key": route.apiKey}
		}
		c.ExtraQuery = map[string]string{"api-version": azureAPIVersion}
		return c
	default:
		c := mimo.NewClient(route.endpoint, route.apiKey, model)
		c.HTTPClient = guardedProviderClient(&http.Client{Timeout: timeout, Transport: mimo.PanelTransport()}, route.guardMode, guard, log, limits)
		if route.name == provider.GitHubCopilot {
			c.ExtraHeaders = map[string]string{"Copilot-Integration-Id": copilotIntegrationID}
		}
		return c
	}
}

// ProviderProfilesConfigured reports whether the provider
// profile store was attached at boot.
func ProviderProfilesConfigured() bool { return providerRecords != nil }

// SwapProviderRecords replaces the provider profile record
// store and returns the previous one. It exists for tests
// that drive the provider doors from outside the package.
func SwapProviderRecords(rec secrets.RecordStore) secrets.RecordStore {
	prev := providerRecords
	providerRecords = rec
	return prev
}
