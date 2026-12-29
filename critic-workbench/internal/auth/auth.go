package auth

import (
	"crypto/rand"
	"encoding/hex"
	"errors"
	"fmt"
	"strings"
	"sync"
	"time"

	"criticworkbench/internal/diag"
)

// Owner identifies whose scope a user and their data belong to.
type Owner string

// Known owners. Cortex was built for exactly these two from birth;
// the demo wave opened signup to everyone, and every member now
// carries their own owner scope. The three named scopes are
// privileged: only operator provisioning (CreateUserProvisioned)
// may assign them, and CreateUser refuses them outright, so an
// uncontrolled request can never mint or claim a privileged
// scope. A member scope must also be unique per account:
// CreateUser uniquifies a scope another account already holds.
const (
	OwnerDavid  Owner = "david"
	OwnerChris  Owner = "chris"
	OwnerShared Owner = "shared"
)

// ReservedOwner reports whether o is one of the privileged owner
// scopes (david, chris, shared) that only operator provisioning
// may assign.
func ReservedOwner(o Owner) bool {
	return o == OwnerDavid || o == OwnerChris || o == OwnerShared
}

// Valid reports whether o names an owner scope. The original
// owners (david, chris, shared) are valid, and so is any
// profile-slug-shaped name: lowercase letters, digits, and
// dashes, never starting or ending with a dash. Anything else
// (uppercase, spaces, underscores, path separators, empty) is
// refused, so an owner string is always safe to use as a scope
// key and inside a record id.
func (o Owner) Valid() bool {
	s := string(o)
	if s == "" || len(s) > 64 {
		return false
	}
	if s[0] == '-' || s[len(s)-1] == '-' {
		return false
	}
	for _, r := range s {
		switch {
		case r >= 'a' && r <= 'z', r >= '0' && r <= '9', r == '-':
		default:
			return false
		}
	}
	return true
}

// Role is a user's permission level.
type Role string

// Role constants.
const (
	RoleAdmin Role = "admin"
	RoleUser  Role = "user"
)

// Valid reports whether r is a known role.
func (r Role) Valid() bool { return r == RoleAdmin || r == RoleUser }

// User is one workbench account. PassHash never holds a plain password.
type User struct {
	ID        string
	Owner     Owner
	Email     string
	Role      Role
	Approved  bool
	PassHash  string
	CreatedAt time.Time
}

// Session is a login token with a hard expiry.
type Session struct {
	Token     string
	UserID    string
	ExpiresAt time.Time
}

// Sentinel errors. Callers should test these with errors.Is.
var (
	ErrDuplicateEmail  = errors.New("auth: duplicate email")
	ErrInvalidOwner    = errors.New("auth: invalid owner")
	ErrOwnerReserved   = errors.New("auth: owner is a reserved scope")
	ErrInvalidRole     = errors.New("auth: invalid role")
	ErrInvalidEmail    = errors.New("auth: invalid email")
	ErrUserNotFound    = errors.New("auth: user not found")
	ErrBadCredentials  = errors.New("auth: bad credentials")
	ErrNotApproved     = errors.New("auth: user not approved")
	ErrForbidden       = errors.New("auth: forbidden")
	ErrSessionNotFound = errors.New("auth: session not found")
	ErrSessionExpired  = errors.New("auth: session expired")
)

// Store is the Phase 0 in-memory user and session store. It is safe for
// concurrent use. Logger, when set, receives refusal and verdict lines;
// that is the diagnostic seam for this module in Phase 0.
type Store struct {
	mu       sync.RWMutex
	users    map[string]User   // by ID
	byEmail  map[string]string // normalised email to ID
	sessions map[string]Session
	keys     map[string]APIKey // by key ID
	// codes holds pending email sign-in codes (codes.go). Memory
	// only by design: outstanding codes do not survive a restart.
	codes *codeStore
	// codeTTL is how long an issued sign-in code stays valid.
	// NewStore seeds it with the CodeTTL default; the server
	// moves it at boot from the named config setting
	// (SignInCodeTTLSec, env CRITIC_SIGNIN_CODE_TTL_SEC), so
	// the lifetime is a setting an operator can change and a
	// dashboard can read, not a compiled constant (the
	// CODE-HARD-001 fix, 2026-12-09). See codes.go.
	codeTTL time.Duration
	nextID  int

	// nextKeyID tracks the highest key-N suffix ever seen,
	// including keys restored by hydration. Key IDs are random
	// hex today, so nothing allocates from this counter; it is
	// kept advanced so a counter-based allocator could never
	// collide with a restored key if one is ever introduced.
	nextKeyID int

	// lastSweep is when expired sessions were last swept from
	// the sessions map. Guarded by mu. See lifecycle.go.
	lastSweep time.Time

	// apiKeyCap, when positive, is the per-user live API key
	// cap. Zero means resolve from the environment or the
	// default. See apikeys.go.
	apiKeyCap int

	// persister, when set by SetPersister, receives every
	// mutation write-through and supplies startup state. Nil
	// means the store is purely in memory.
	persister Persister

	// log receives persistence failure refusals. Nil means quiet.
	log *diag.Logger

	// Logger receives diagnostic lines. Nil means quiet.
	Logger func(format string, args ...any)
}

func (s *Store) logf(format string, args ...any) {
	if s != nil && s.Logger != nil {
		s.Logger(format, args...)
	}
}

// NewStore returns an empty in-memory store.
func NewStore() *Store {
	return &Store{
		users:    make(map[string]User),
		byEmail:  make(map[string]string),
		sessions: make(map[string]Session),
		keys:     make(map[string]APIKey),
		codes:    newCodeStore(),
		codeTTL:  CodeTTL,
	}
}

func normaliseEmail(email string) string {
	return strings.ToLower(strings.TrimSpace(email))
}

func validEmail(email string) bool {
	if email == "" || strings.ContainsAny(email, " \t\r\n") {
		return false
	}
	at := strings.LastIndex(email, "@")
	return at > 0 && at < len(email)-1 && strings.Contains(email[at+1:], ".")
}

// CreateUser validates every field, hashes the password, and refuses a
// duplicate email (case insensitive). Approved starts false: signup is
// gated, and an admin approves accounts with SetApproved. The returned
// user therefore cannot log in until approved, which is fail closed.
//
// The owner scope is made safe here, at the one choke point every
// creation path passes through: a reserved scope (david, chris,
// shared) is refused with ErrOwnerReserved, and a scope another
// account already holds is uniquified with a numeric suffix (base-2,
// base-3, ...), the profile slug convention. An account's owner is
// therefore unique per account and can never be an existing
// privileged scope, however the request derived it.
func (s *Store) CreateUser(owner Owner, email string, role Role, password string) (User, error) {
	return s.createUser(owner, email, role, password, false)
}

// CreateUserProvisioned is the operator creation path: bootstrap,
// first-run setup, and admin provisioning call it to place an
// account in an owner scope deliberately, including a reserved
// scope and a scope another account already holds (a second agent
// account under one owner is an operator decision). Public signup
// never calls it.
func (s *Store) CreateUserProvisioned(owner Owner, email string, role Role, password string) (User, error) {
	return s.createUser(owner, email, role, password, true)
}

func (s *Store) createUser(owner Owner, email string, role Role, password string, provisioned bool) (User, error) {
	email = normaliseEmail(email)
	if !owner.Valid() {
		s.logf("auth: create user refused owner=%q reason=invalid_owner", owner)
		return User{}, ErrInvalidOwner
	}
	if !role.Valid() {
		s.logf("auth: create user refused role=%q reason=invalid_role", role)
		return User{}, ErrInvalidRole
	}
	if !validEmail(email) {
		s.logf("auth: create user refused reason=invalid_email")
		return User{}, ErrInvalidEmail
	}
	hash, err := HashPassword(password)
	if err != nil {
		s.logf("auth: create user refused reason=%v", err)
		return User{}, err
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	if existingID, exists := s.byEmail[email]; exists {
		s.logf("auth: create user refused user=%s reason=duplicate_email", existingID)
		return User{}, ErrDuplicateEmail
	}
	if !provisioned {
		if ReservedOwner(owner) {
			s.logf("auth: create user refused owner=%q reason=owner_reserved", owner)
			return User{}, ErrOwnerReserved
		}
		if unique := s.uniqueOwnerLocked(owner); unique != owner {
			s.logf("auth: create user owner uniquified requested=%q assigned=%q reason=owner_taken", owner, unique)
			owner = unique
		}
	}
	s.nextID++
	u := User{
		ID:        fmt.Sprintf("user-%d", s.nextID),
		Owner:     owner,
		Email:     email,
		Role:      role,
		Approved:  false,
		PassHash:  hash,
		CreatedAt: time.Now().UTC(),
	}
	s.users[u.ID] = u
	s.byEmail[email] = u.ID
	s.persistUser(u)
	s.logf("auth: user created id=%s owner=%s role=%s", u.ID, u.Owner, u.Role)
	return u, nil
}

// ownerHeldLocked reports whether any existing account holds the
// owner scope. The caller must hold s.mu.
func (s *Store) ownerHeldLocked(owner Owner) bool {
	for _, u := range s.users {
		if u.Owner == owner {
			return true
		}
	}
	return false
}

// uniqueOwnerLocked returns base when no account holds it, else
// base with the first free numeric suffix (base-2, base-3, ...),
// skipping reserved scopes as candidates. The caller must hold
// s.mu. The base is trimmed when a suffix would push the result
// past the owner length cap, so the result always passes Valid.
func (s *Store) uniqueOwnerLocked(base Owner) Owner {
	if !s.ownerHeldLocked(base) {
		return base
	}
	for n := 2; ; n++ {
		suffix := fmt.Sprintf("-%d", n)
		trimmed := string(base)
		if len(trimmed)+len(suffix) > 64 {
			trimmed = strings.TrimRight(trimmed[:64-len(suffix)], "-")
		}
		candidate := Owner(trimmed + suffix)
		if !ReservedOwner(candidate) && !s.ownerHeldLocked(candidate) {
			return candidate
		}
	}
}

// SetApproved toggles the signup approval gate for a user.
func (s *Store) SetApproved(userID string, approved bool) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	u, ok := s.users[userID]
	if !ok {
		return ErrUserNotFound
	}
	u.Approved = approved
	s.users[userID] = u
	s.persistUser(u)
	s.logf("auth: user approval set id=%s approved=%v", userID, approved)
	return nil
}

// GetUser returns a user by ID.
func (s *Store) GetUser(userID string) (User, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	u, ok := s.users[userID]
	if !ok {
		return User{}, ErrUserNotFound
	}
	return u, nil
}

// GetUserByEmail returns a user by email, case insensitive.
// UserByOwner returns the account holding the given owner
// slug: the lookup a run's owner needs to reach its results
// email (run records carry the slug, never the address).
func (s *Store) UserByOwner(owner Owner) (User, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	for _, u := range s.users {
		if u.Owner == owner {
			return u, nil
		}
	}
	return User{}, ErrUserNotFound
}

func (s *Store) GetUserByEmail(email string) (User, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()
	id, ok := s.byEmail[normaliseEmail(email)]
	if !ok {
		return User{}, ErrUserNotFound
	}
	return s.users[id], nil
}

// Authenticate checks email and password and approval in one step.
// Any failure is ErrBadCredentials or ErrNotApproved, never a login.
// UserCount reports how many accounts exist. The first-run setup
// flow uses it: setup is open only while the count is zero.
func (s *Store) UserCount() int {
	s.mu.RLock()
	defer s.mu.RUnlock()
	return len(s.users)
}

// checkPassword is the verification seam Authenticate uses for
// every password decision. It is a variable so tests can count
// invocations and prove the unknown-email path performs the same
// PBKDF2 work as the known-account path (finding 10), instead of
// measuring wall clock time.
var checkPassword = CheckPassword

func (s *Store) Authenticate(email, password string) (User, error) {
	u, err := s.GetUserByEmail(email)
	if err != nil {
		// Unknown email: run the same PBKDF2 verification a known
		// account would get, against the package dummy hash, before
		// refusing. Without this the refusal returns immediately
		// and response timing reveals which emails have accounts
		// (re-audit finding 10). The result is deliberately
		// discarded; an unknown email never authenticates.
		_ = checkPassword(dummyPasswordHash(), password)
		// No identifier is logged here on purpose: recording the
		// attempted email would rebuild the account-existence
		// oracle the dummy verification above removes (finding 13).
		s.logf("auth: login refused reason=unknown_user")
		return User{}, ErrBadCredentials
	}
	if !checkPassword(u.PassHash, password) {
		s.logf("auth: login refused user=%s reason=bad_password", u.ID)
		return User{}, ErrBadCredentials
	}
	if !u.Approved {
		s.logf("auth: login refused user=%s reason=not_approved", u.ID)
		return User{}, ErrNotApproved
	}
	return u, nil
}

// CreateSession issues a random token for an existing, approved user.
// A non-positive ttl produces an already expired session, which
// ValidateSession will refuse; callers should pass a positive ttl.
func (s *Store) CreateSession(userID string, ttl time.Duration) (Session, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	u, ok := s.users[userID]
	if !ok {
		return Session{}, ErrUserNotFound
	}
	if !u.Approved {
		return Session{}, ErrNotApproved
	}
	buf := make([]byte, 32)
	if _, err := rand.Read(buf); err != nil {
		return Session{}, fmt.Errorf("auth: read session randomness: %w", err)
	}
	sess := Session{
		Token:     hex.EncodeToString(buf),
		UserID:    userID,
		ExpiresAt: time.Now().UTC().Add(ttl),
	}
	s.sessions[sess.Token] = sess
	s.persistSession(sess)
	s.logf("auth: session created user=%s expires=%s", userID, sess.ExpiresAt.Format(time.RFC3339))
	return sess, nil
}

// ValidateSession returns the session and its user, or an error.
// Expired sessions are deleted and refused.
func (s *Store) ValidateSession(token string) (Session, User, error) {
	if strings.TrimSpace(token) == "" {
		return Session{}, User{}, ErrSessionNotFound
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	// Opportunistic session sweep (lifecycle.go): expired
	// sessions are removed at most once a minute, piggybacked
	// on validation traffic instead of a background goroutine.
	// The requested token is peeked first so the sweep can
	// never change this call's own outcome: a live token is
	// never swept, a missing token stays missing, and an
	// expired token is left for the branch below so it still
	// reports ErrSessionExpired rather than not found.
	now := time.Now().UTC()
	if sess, ok := s.sessions[token]; !ok || now.Before(sess.ExpiresAt) {
		s.sweepIfDueLocked(now)
	}
	sess, ok := s.sessions[token]
	if !ok {
		return Session{}, User{}, ErrSessionNotFound
	}
	if !time.Now().UTC().Before(sess.ExpiresAt) {
		delete(s.sessions, token)
		s.logf("auth: session refused user=%s reason=expired", sess.UserID)
		return Session{}, User{}, ErrSessionExpired
	}
	u, ok := s.users[sess.UserID]
	if !ok {
		delete(s.sessions, token)
		return Session{}, User{}, ErrUserNotFound
	}
	return sess, u, nil
}

// RevokeSession deletes a session if present.
func (s *Store) RevokeSession(token string) {
	s.mu.Lock()
	defer s.mu.Unlock()
	delete(s.sessions, token)
	s.dropSession(token)
}

// RequireAdmin returns nil only for an approved admin user.
func RequireAdmin(u User) error {
	if u.Role != RoleAdmin {
		return ErrForbidden
	}
	if !u.Approved {
		return ErrNotApproved
	}
	if u.ID == "" {
		return ErrForbidden
	}
	return nil
}

// IsAdmin is the boolean form of RequireAdmin.
func IsAdmin(u User) bool { return RequireAdmin(u) == nil }

// RequireAdminSession validates a session token and then applies
// RequireAdmin. Any failure is a refusal.
func (s *Store) RequireAdminSession(token string) (User, error) {
	_, u, err := s.ValidateSession(token)
	if err != nil {
		return User{}, err
	}
	if err := RequireAdmin(u); err != nil {
		s.logf("auth: admin gate refused user=%s role=%s", u.ID, u.Role)
		return User{}, err
	}
	return u, nil
}

// ChangePassword verifies the old password, sets a new hash, and revokes
// every existing session for the user, so a password change logs out
// every other device. Fail closed on every step.
func (s *Store) ChangePassword(userID, oldPassword, newPassword string) error {
	s.mu.Lock()
	defer s.mu.Unlock()
	u, ok := s.users[userID]
	if !ok {
		return ErrUserNotFound
	}
	if !CheckPassword(u.PassHash, oldPassword) {
		s.logf("auth: password change refused user=%s reason=bad_old_password", userID)
		return ErrBadCredentials
	}
	hash, err := HashPassword(newPassword)
	if err != nil {
		return err
	}
	u.PassHash = hash
	s.users[userID] = u
	s.persistUser(u)
	for tok, sess := range s.sessions {
		if sess.UserID == userID {
			delete(s.sessions, tok)
			// The revocation must persist too, or the deleted
			// sessions would resurrect on the next restart and
			// undo the password change's logout-everywhere.
			s.dropSession(tok)
		}
	}
	s.logf("auth: password changed user=%s sessions_revoked=true", userID)
	return nil
}
