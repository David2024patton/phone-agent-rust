// Package ghapp is the workbench server's GitHub App identity
// (David's order, 2026-11-07, TODO T-H.12): the server holds the
// app's private key in its own config, mints a short-lived app
// JWT per call, exchanges it for a per-installation access token,
// and fetches private repos the app is installed on. The token
// exists only in this process's memory and in the Authorization
// header of the fetch it was minted for. It is never persisted,
// never logged, and never handed to any caller: agents
// authenticate to the workbench with their own keys, and the
// workbench authenticates to GitHub as the app. Two separate
// layers, by design.
//
// The app is read-only by its GitHub-side permissions (contents
// read, metadata read); this package only ever issues GETs for
// repo data plus the two POSTs the token exchange itself needs.
package ghapp

import (
	"context"
	"crypto"
	"crypto/rand"
	"crypto/rsa"
	"crypto/sha256"
	"crypto/x509"
	"encoding/base64"
	"encoding/json"
	"encoding/pem"
	"errors"
	"fmt"
	"io"
	"net/http"
	"strconv"
	"strings"
	"sync"
	"time"

	"criticworkbench/internal/diag"
)

// DefaultBaseURL is the GitHub API root. APIBase on the Minter is
// a field so tests can point the minter at a local server.
const DefaultBaseURL = "https://api.github.com"

// refreshMargin is how early a cached installation token is
// re-minted: a token handed out for a fetch must still be valid
// when the fetch finishes, not just when it starts.
const refreshMargin = 5 * time.Minute

// NotInstalledError reports that the GitHub App is not installed
// on the named repository. Its text is client-facing by design:
// it names the fix and carries no raw GitHub response.
type NotInstalledError struct {
	Owner string
	Repo  string
}

func (e *NotInstalledError) Error() string {
	return fmt.Sprintf("the GitHub App is not installed on %s/%s for your account: install the Critic Workbench GitHub App on that repository and connect it to your workbench account, then run it again", e.Owner, e.Repo)
}

// ErrNotFound reports that GitHub has no installation with the
// given id for this app (the bind path's unknown-id answer).
var ErrNotFound = errors.New("ghapp: no such installation for this app")

// IsNotInstalled reports whether err is (or wraps) a
// *NotInstalledError.
func IsNotInstalled(err error) bool {
	var target *NotInstalledError
	return errors.As(err, &target)
}

type cachedToken struct {
	token     string
	expiresAt time.Time
}

// Minter mints GitHub App installation tokens. Safe for
// concurrent use.
type Minter struct {
	APIBase string
	Client  *http.Client

	appID int64
	key   *rsa.PrivateKey
	log   *diag.Logger
	now   func() time.Time

	mu    sync.Mutex
	cache map[int64]cachedToken
}

// New builds a Minter from the app id and the base64-encoded PEM
// private key exactly as the server config carries them
// (CRITIC_GHAPP_ID, CRITIC_GHAPP_KEY_B64). Both PKCS1 and PKCS8
// PEM encodings are accepted. Errors name the defect only; key
// material is never echoed into an error or a log line.
func New(appID, keyB64 string, log *diag.Logger) (*Minter, error) {
	id, err := strconv.ParseInt(strings.TrimSpace(appID), 10, 64)
	if err != nil || id <= 0 {
		return nil, fmt.Errorf("ghapp: app id %q is not a positive number", appID)
	}
	raw, err := decodeKeyB64(keyB64)
	if err != nil {
		return nil, errors.New("ghapp: private key is not valid base64")
	}
	key, err := parsePrivateKey(raw)
	if err != nil {
		return nil, err
	}
	if log == nil {
		log = diag.Discard("ghapp")
	}
	return &Minter{
		APIBase: DefaultBaseURL,
		Client:  &http.Client{Timeout: 30 * time.Second},
		appID:   id,
		key:     key,
		log:     log,
		now:     time.Now,
		cache:   make(map[int64]cachedToken),
	}, nil
}

func decodeKeyB64(s string) ([]byte, error) {
	s = strings.TrimSpace(s)
	if raw, err := base64.StdEncoding.DecodeString(s); err == nil {
		return raw, nil
	}
	return base64.RawStdEncoding.DecodeString(s)
}

func parsePrivateKey(pemBytes []byte) (*rsa.PrivateKey, error) {
	block, _ := pem.Decode(pemBytes)
	if block == nil {
		return nil, errors.New("ghapp: private key is not a PEM block")
	}
	if k, err := x509.ParsePKCS1PrivateKey(block.Bytes); err == nil {
		return k, nil
	}
	parsed, err := x509.ParsePKCS8PrivateKey(block.Bytes)
	if err != nil {
		return nil, errors.New("ghapp: private key parses as neither PKCS1 nor PKCS8")
	}
	k, ok := parsed.(*rsa.PrivateKey)
	if !ok {
		return nil, errors.New("ghapp: private key is not an RSA key")
	}
	return k, nil
}

// appJWT builds the short-lived RS256 JWT GitHub accepts as the
// app itself: issued 60 seconds in the past for clock skew,
// expiring 9 minutes out (GitHub's cap is 10).
func (m *Minter) appJWT() (string, error) {
	now := m.now()
	header, err := json.Marshal(map[string]string{"alg": "RS256", "typ": "JWT"})
	if err != nil {
		return "", err
	}
	claims, err := json.Marshal(map[string]int64{
		"iss": m.appID,
		"iat": now.Add(-60 * time.Second).Unix(),
		"exp": now.Add(9 * time.Minute).Unix(),
	})
	if err != nil {
		return "", err
	}
	enc := base64.RawURLEncoding.EncodeToString
	unsigned := enc(header) + "." + enc(claims)
	sum := sha256.Sum256([]byte(unsigned))
	sig, err := rsa.SignPKCS1v15(rand.Reader, m.key, crypto.SHA256, sum[:])
	if err != nil {
		return "", fmt.Errorf("ghapp: signing the app JWT: %w", err)
	}
	return unsigned + "." + enc(sig), nil
}

func (m *Minter) do(ctx context.Context, method, path string) ([]byte, int, error) {
	jwt, err := m.appJWT()
	if err != nil {
		return nil, 0, err
	}
	req, err := http.NewRequestWithContext(ctx, method, m.APIBase+path, nil)
	if err != nil {
		return nil, 0, err
	}
	req.Header.Set("Authorization", "Bearer "+jwt)
	req.Header.Set("Accept", "application/vnd.github+json")
	req.Header.Set("User-Agent", "cortex-critic-workbench/1")
	req.Header.Set("X-GitHub-Api-Version", "2022-11-28")
	resp, err := m.Client.Do(req)
	if err != nil {
		return nil, 0, fmt.Errorf("ghapp: %s %s: %w", method, path, err)
	}
	defer resp.Body.Close()
	raw, err := io.ReadAll(io.LimitReader(resp.Body, 1<<20))
	if err != nil {
		return nil, resp.StatusCode, err
	}
	return raw, resp.StatusCode, nil
}

// InstallationID resolves the app's installation on one repo. A
// repo the app is not installed on returns *NotInstalledError.
func (m *Minter) InstallationID(ctx context.Context, owner, repo string) (int64, error) {
	raw, status, err := m.do(ctx, http.MethodGet, "/repos/"+owner+"/"+repo+"/installation")
	if err != nil {
		return 0, err
	}
	if status == http.StatusNotFound {
		return 0, &NotInstalledError{Owner: owner, Repo: repo}
	}
	if status < 200 || status > 299 {
		return 0, fmt.Errorf("ghapp: installation lookup for %s/%s: status %d", owner, repo, status)
	}
	var body struct {
		ID int64 `json:"id"`
	}
	if err := json.Unmarshal(raw, &body); err != nil || body.ID <= 0 {
		return 0, fmt.Errorf("ghapp: installation lookup for %s/%s: unreadable response", owner, repo)
	}
	return body.ID, nil
}

// InstallationInfo is what GitHub reports about one
// installation of the app: which account it belongs to and
// whether it is currently suspended.
type InstallationInfo struct {
	ID           int64
	AccountLogin string
	TargetType   string
	Suspended    bool
}

// Installation reads one installation by id (the bind path: a
// tenant claims an installation, and the server verifies it
// really exists for this app and learns the GitHub account it
// belongs to, instead of trusting anything the caller typed).
func (m *Minter) Installation(ctx context.Context, installationID int64) (InstallationInfo, error) {
	raw, status, err := m.do(ctx, http.MethodGet, fmt.Sprintf("/app/installations/%d", installationID))
	if err != nil {
		return InstallationInfo{}, err
	}
	if status == http.StatusNotFound {
		return InstallationInfo{}, fmt.Errorf("%w: %d", ErrNotFound, installationID)
	}
	if status < 200 || status > 299 {
		return InstallationInfo{}, fmt.Errorf("ghapp: installation %d lookup: status %d", installationID, status)
	}
	var body struct {
		ID          int64  `json:"id"`
		SuspendedAt string `json:"suspended_at"`
		Account     struct {
			Login string `json:"login"`
			Type  string `json:"type"`
		} `json:"account"`
	}
	if err := json.Unmarshal(raw, &body); err != nil || body.ID <= 0 {
		return InstallationInfo{}, errors.New("ghapp: installation lookup returned an unreadable response")
	}
	return InstallationInfo{
		ID:           body.ID,
		AccountLogin: body.Account.Login,
		TargetType:   body.Account.Type,
		Suspended:    body.SuspendedAt != "",
	}, nil
}

// TokenForRepo returns a live installation token for the repo,
// minting a fresh one only when the cache holds none or the
// cached one is inside the refresh margin. Tokens live in memory
// only, keyed by installation id.
func (m *Minter) TokenForRepo(ctx context.Context, owner, repo string) (string, error) {
	installationID, err := m.InstallationID(ctx, owner, repo)
	if err != nil {
		return "", err
	}
	return m.TokenForInstallation(ctx, installationID)
}

// TokenForInstallation returns a live token for one installation
// id, with the same cache and refresh margin as TokenForRepo.
// The multi-tenant fetch path calls this only after it has
// verified the installation belongs to the calling tenant.
func (m *Minter) TokenForInstallation(ctx context.Context, installationID int64) (string, error) {
	m.mu.Lock()
	if c, ok := m.cache[installationID]; ok && m.now().Add(refreshMargin).Before(c.expiresAt) {
		token := c.token
		m.mu.Unlock()
		return token, nil
	}
	m.mu.Unlock()

	raw, status, err := m.do(ctx, http.MethodPost, fmt.Sprintf("/app/installations/%d/access_tokens", installationID))
	if err != nil {
		return "", err
	}
	if status < 200 || status > 299 {
		return "", fmt.Errorf("ghapp: token mint for installation %d: status %d", installationID, status)
	}
	var body struct {
		Token     string    `json:"token"`
		ExpiresAt time.Time `json:"expires_at"`
	}
	if err := json.Unmarshal(raw, &body); err != nil || body.Token == "" {
		return "", errors.New("ghapp: token mint returned an unreadable response")
	}
	m.mu.Lock()
	m.cache[installationID] = cachedToken{token: body.Token, expiresAt: body.ExpiresAt}
	m.mu.Unlock()
	m.log.Info("ghapp", "token_minted", "installation token minted", "installation", installationID, "expires_at", body.ExpiresAt.UTC().Format(time.RFC3339))
	return body.Token, nil
}

// Repositories lists the full names (owner/repo) one
// installation can reach, authenticated with that
// installation's own token. The results connect flow uses it
// to verify a claimed results repo really is inside the
// installation before anything is bound, and the same check
// keeps a code-repo bind honest about scope.
func (m *Minter) Repositories(ctx context.Context, installationID int64) ([]string, error) {
	token, err := m.TokenForInstallation(ctx, installationID)
	if err != nil {
		return nil, err
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, m.APIBase+"/installation/repositories?per_page=100", nil)
	if err != nil {
		return nil, err
	}
	req.Header.Set("Authorization", "Bearer "+token)
	req.Header.Set("Accept", "application/vnd.github+json")
	req.Header.Set("User-Agent", "cortex-critic-workbench/1")
	req.Header.Set("X-GitHub-Api-Version", "2022-11-28")
	resp, err := m.Client.Do(req)
	if err != nil {
		return nil, fmt.Errorf("ghapp: listing installation repositories: %w", err)
	}
	defer resp.Body.Close()
	raw, err := io.ReadAll(io.LimitReader(resp.Body, 4<<20))
	if err != nil {
		return nil, err
	}
	if resp.StatusCode < 200 || resp.StatusCode > 299 {
		return nil, fmt.Errorf("ghapp: listing installation repositories: status %d", resp.StatusCode)
	}
	var body struct {
		Repositories []struct {
			FullName string `json:"full_name"`
		} `json:"repositories"`
	}
	if err := json.Unmarshal(raw, &body); err != nil {
		return nil, errors.New("ghapp: installation repositories returned an unreadable response")
	}
	out := make([]string, 0, len(body.Repositories))
	for _, r := range body.Repositories {
		if r.FullName != "" {
			out = append(out, r.FullName)
		}
	}
	return out, nil
}
