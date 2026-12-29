// Package grants is the workbench's reading seam to the ONE
// AlphaFlux people source (David's order 2026-11-04, TODO
// T-B.26): the AlphaFlux user database, a SurrealDB instance
// (namespace alphaflux, database main) whose product_grant
// table carries rows {email, product, granted_by, created,
// revoked}. A row for product "critic" that is not revoked is
// David's allow decision for one person's workbench owner
// space; a revoked or absent row means no space.
//
// This package only reads. It never writes a grant, and a
// lookup failure is always an error, never a silent grant and
// never a silent deny: the caller decides what a failure means
// and says so on the diag channel. Whether a grant decides
// access at all is the caller's business too: step 1 of T-B.26
// wires this seam in shadow mode, where the local privileged
// rule still decides and this package's answers are only
// compared against it (cmd/workbench/grant_shadow.go).
//
// Wire facts, proven by the Cortex side's identical link
// (shipped 2026-11-04): the credential is scoped to the
// alphaflux database, so the /signin body must carry the
// namespace and database alongside user and pass, and /sql
// refuses Basic auth, so queries carry the signin token as a
// bearer alongside a USE statement naming the same namespace
// and database. The credential value is never logged here or
// anywhere else.
package grants

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"strings"
	"sync"
	"time"

	"criticworkbench/internal/diag"
)

// ProductCritic is the product key this workbench reads grants
// for. The AlphaFlux database holds one product_grant table for
// every product; Cortex reads the same table with "cortex".
const ProductCritic = "critic"

// The namespace and database of the one AlphaFlux user
// database. They are facts of that database, named by the
// database-scoped credential itself, not configuration.
const (
	afNamespace = "alphaflux"
	afDatabase  = "main"
)

// tokenCacheAge bounds how long a signin token is reused
// before the client signs in again. It mirrors the Cortex
// link's proven value; the tokens outlive it comfortably.
const tokenCacheAge = 50 * time.Minute

// defaultHTTPTimeout bounds one AlphaFlux database round trip
// when the caller does not supply its own HTTP client.
const defaultHTTPTimeout = 30 * time.Second

// ErrNotConfigured is returned by lookups and probes on an
// unconfigured client: no grant source was configured, so there
// is no answer to give. Callers check Configured first; this
// error exists so a missed check fails loud, not silent.
var ErrNotConfigured = errors.New("grants: AlphaFlux grant source is not configured")

// Config carries the grant source connection values. Pass is
// the database-scoped credential: it lives in server-side
// configuration only and is never logged.
type Config struct {
	URL  string
	User string
	Pass string
	// CacheTTL bounds how long one email's lookup result is
	// reused before the source is asked again. Zero or negative
	// disables the result cache (every lookup asks the source).
	CacheTTL time.Duration
}

// Checker is the seam handlers depend on: the grant source
// behind an interface, so tests substitute a stub and the
// unconfigured state is a value, not a special case scattered
// through call sites. A nil Checker, or one reporting
// Configured false, means "not configured": the local rule
// decides alone.
type Checker interface {
	Configured() bool
	Granted(ctx context.Context, email string) (bool, error)
	Probe(ctx context.Context) error
}

// Client reads product_grant rows from the AlphaFlux database.
// It signs in lazily on first use, caches the token, and caches
// lookup results for the configured TTL. Safe for concurrent
// use.
type Client struct {
	cfg Config
	log *diag.Logger
	// HTTP is the client used for the database round trips;
	// nil selects a default with a bounded timeout.
	HTTP *http.Client

	mu    sync.Mutex
	tok   string
	tokAt time.Time
	cache map[string]cacheEntry
}

type cacheEntry struct {
	granted bool
	at      time.Time
}

// New builds a Client from cfg. An incomplete cfg is not an
// error: the client reports Configured false and its lookups
// return ErrNotConfigured, which is how the unconfigured state
// (the local rule decides alone) is carried.
func New(cfg Config, log *diag.Logger) *Client {
	cfg.URL = strings.TrimRight(strings.TrimSpace(cfg.URL), "/")
	cfg.User = strings.TrimSpace(cfg.User)
	return &Client{cfg: cfg, log: log, cache: map[string]cacheEntry{}}
}

// Configured reports whether all three connection values are
// set. The workbench config layer already refuses a partial
// set at validation; this check is the seam's own guard for
// direct constructions.
func (c *Client) Configured() bool {
	return c != nil && c.cfg.URL != "" && c.cfg.User != "" && c.cfg.Pass != ""
}

func (c *Client) httpClient() *http.Client {
	if c.HTTP != nil {
		return c.HTTP
	}
	return &http.Client{Timeout: defaultHTTPTimeout}
}

// Probe attempts a signin and nothing else, in the mail
// self-check's spirit (internal/mailer.Probe): it proves the
// configured path connects and authenticates, and changes no
// state on either side. Boot runs it when the source is
// configured so a dead grant source is a boot refusal line,
// not a surprise at the step that flips access over to it.
func (c *Client) Probe(ctx context.Context) error {
	if !c.Configured() {
		return ErrNotConfigured
	}
	_, err := c.token(ctx)
	return err
}

// Granted reports whether email holds a live (granted and not
// revoked) "critic" row in product_grant. Successful lookups
// are cached for the configured TTL; errors are never cached
// and never converted into an answer. A product_grant table
// that does not exist yet reads as no grants: the AlphaFlux
// database is schemaless and the table is born with the first
// grant write, the same reading the Cortex link ships.
func (c *Client) Granted(ctx context.Context, email string) (bool, error) {
	if !c.Configured() {
		return false, ErrNotConfigured
	}
	email = strings.ToLower(strings.TrimSpace(email))
	if email == "" {
		return false, errors.New("grants: lookup asked for an empty email")
	}
	if granted, ok := c.cached(email); ok {
		return granted, nil
	}
	rows, err := c.query(ctx,
		"SELECT email, revoked FROM product_grant WHERE product = "+sqlQuote(ProductCritic)+
			" AND email = "+sqlQuote(email)+";")
	if err != nil {
		if strings.Contains(err.Error(), "does not exist") {
			c.storeCache(email, false)
			return false, nil
		}
		if c.log != nil {
			c.log.Error("grants", "grant_lookup_failed", "AlphaFlux grant lookup failed; no answer was given", "email", email, "error", err.Error())
		}
		return false, err
	}
	granted := false
	for _, row := range rows {
		revoked, err := grantRevoked(row["revoked"])
		if err != nil {
			if c.log != nil {
				c.log.Error("grants", "grant_lookup_failed", "AlphaFlux grant row could not be read; no answer was given", "email", email, "error", err.Error())
			}
			return false, err
		}
		if !revoked {
			// One live row is the grant. A person can also hold
			// older revoked rows (revoking closes a row and a
			// later grant writes a new one), so the scan does
			// not stop at the first row it sees.
			granted = true
		}
	}
	if c.log != nil {
		c.log.Verdict("grants", "grant_lookup", "AlphaFlux grant lookup answered", "email", email, "granted", granted)
	}
	c.storeCache(email, granted)
	return granted, nil
}

func (c *Client) cached(email string) (bool, bool) {
	if c.cfg.CacheTTL <= 0 {
		return false, false
	}
	c.mu.Lock()
	defer c.mu.Unlock()
	entry, ok := c.cache[email]
	if !ok || time.Since(entry.at) >= c.cfg.CacheTTL {
		return false, false
	}
	return entry.granted, true
}

func (c *Client) storeCache(email string, granted bool) {
	if c.cfg.CacheTTL <= 0 {
		return
	}
	c.mu.Lock()
	defer c.mu.Unlock()
	c.cache[email] = cacheEntry{granted: granted, at: time.Now()}
}

// grantRevoked reads one product_grant row's revoked field.
// Accepted shapes, covering what the AlphaFlux side writes and
// what a hand edit in the database might plausibly leave:
//   - absent or JSON null: live (the row was never revoked)
//   - false: live; true: revoked
//   - "" (the empty string the grant writers stamp at grant
//     time): live; any other string, read as a revocation
//     timestamp: revoked
//   - 0: live; any other number: revoked
//
// Any other shape (an object, an array) is an error: the
// reader fails loud rather than guessing at someone's access.
func grantRevoked(v any) (bool, error) {
	switch t := v.(type) {
	case nil:
		return false, nil
	case bool:
		return t, nil
	case string:
		return t != "", nil
	case float64:
		return t != 0, nil
	default:
		return false, fmt.Errorf("grants: revoked field has unexpected type %T", v)
	}
}

// token returns the cached signin token, fetching a fresh one
// when the cache is empty or older than tokenCacheAge. The
// signin body names the namespace and database because the
// credential is scoped to them; a root-style body is refused.
func (c *Client) token(ctx context.Context) (string, error) {
	c.mu.Lock()
	if c.tok != "" && time.Since(c.tokAt) < tokenCacheAge {
		tok := c.tok
		c.mu.Unlock()
		return tok, nil
	}
	c.mu.Unlock()
	body, err := json.Marshal(struct {
		User string `json:"user"`
		Pass string `json:"pass"`
		NS   string `json:"ns"`
		DB   string `json:"db"`
	}{User: c.cfg.User, Pass: c.cfg.Pass, NS: afNamespace, DB: afDatabase})
	if err != nil {
		return "", err
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodPost, c.cfg.URL+"/signin", bytes.NewReader(body))
	if err != nil {
		return "", err
	}
	req.Header.Set("Content-Type", "application/json")
	req.Header.Set("Accept", "application/json")
	resp, err := c.httpClient().Do(req)
	if err != nil {
		return "", fmt.Errorf("grants: signin request: %w", err)
	}
	defer resp.Body.Close()
	raw, err := io.ReadAll(io.LimitReader(resp.Body, 1<<20))
	if err != nil {
		return "", err
	}
	var out struct {
		Token string `json:"token"`
	}
	if err := json.Unmarshal(raw, &out); err != nil || out.Token == "" {
		// The status only, never the body: a refusal body could
		// carry anything, and the credential never echoes back.
		return "", fmt.Errorf("grants: signin failed (HTTP %s)", resp.Status)
	}
	c.mu.Lock()
	c.tok = out.Token
	c.tokAt = time.Now()
	c.mu.Unlock()
	return out.Token, nil
}

type stmtResult struct {
	Result json.RawMessage `json:"result"`
	Status string          `json:"status"`
}

// queryOnce is one authenticated SQL round trip; it returns
// the raw envelope body for query to decode.
func (c *Client) queryOnce(ctx context.Context, sql string) ([]byte, error) {
	tok, err := c.token(ctx)
	if err != nil {
		return nil, err
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodPost,
		c.cfg.URL+"/sql", bytes.NewBufferString("USE NS "+afNamespace+" DB "+afDatabase+";\n"+sql))
	if err != nil {
		return nil, err
	}
	req.Header.Set("Content-Type", "text/plain")
	req.Header.Set("Accept", "application/json")
	req.Header.Set("surreal-ns", afNamespace)
	req.Header.Set("surreal-db", afDatabase)
	req.Header.Set("Authorization", "Bearer "+tok)
	resp, err := c.httpClient().Do(req)
	if err != nil {
		return nil, fmt.Errorf("grants: sql request: %w", err)
	}
	defer resp.Body.Close()
	raw, err := io.ReadAll(io.LimitReader(resp.Body, 8<<20))
	if err != nil {
		return nil, err
	}
	if resp.StatusCode != http.StatusOK {
		return nil, fmt.Errorf("grants: sql refused (HTTP %s)", resp.Status)
	}
	return raw, nil
}

// query runs one statement and returns its rows as generic
// maps. A statement error inside the 200 envelope is a real
// error here, never a silent empty result. A 401 drops the
// cached token and retries once, so a rotated token never
// wedges the seam.
func (c *Client) query(ctx context.Context, sql string) ([]map[string]any, error) {
	raw, err := c.queryOnce(ctx, sql)
	if err != nil && strings.Contains(err.Error(), "HTTP 401") {
		c.mu.Lock()
		c.tok = ""
		c.mu.Unlock()
		raw, err = c.queryOnce(ctx, sql)
	}
	if err != nil {
		return nil, err
	}
	var env []stmtResult
	if err := json.Unmarshal(raw, &env); err != nil {
		return nil, fmt.Errorf("grants: decoding sql response: %w", err)
	}
	if len(env) == 0 {
		return nil, errors.New("grants: empty sql response")
	}
	// The first envelope entry is the USE statement; the rows
	// are in the last one. Every entry must be OK.
	for _, e := range env {
		if e.Status != "OK" {
			return nil, fmt.Errorf("grants: statement failed: %s", string(e.Result))
		}
	}
	last := env[len(env)-1]
	if len(last.Result) == 0 || string(last.Result) == "null" {
		return nil, nil
	}
	var rows []map[string]any
	if err := json.Unmarshal(last.Result, &rows); err != nil {
		return nil, fmt.Errorf("grants: decoding sql rows: %w", err)
	}
	return rows, nil
}

// sqlQuote renders s as a single-quoted SurrealQL string
// literal, escaping the two characters that could break out.
func sqlQuote(s string) string {
	return "'" + strings.ReplaceAll(strings.ReplaceAll(s, "\\", "\\\\"), "'", "\\'") + "'"
}
