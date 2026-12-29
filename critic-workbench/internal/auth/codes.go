package auth

import (
	"crypto/rand"
	"crypto/sha256"
	"crypto/subtle"
	"encoding/base64"
	"encoding/hex"
	"errors"
	"fmt"
	"math/big"
	"time"
)

// Email sign-in codes (David's no-passwords rule, 2026-10-30):
// people sign in with an email address and a 6 digit code sent to
// that address, never a password. This file is the code half of
// the auth store; the HTTP half lives in cmd/workbench
// (codelogin.go), and delivery goes through internal/mailer.
//
// Safety shape, mirroring the proven Cortex code login:
//   - 6 digits drawn from crypto/rand. Only the SHA-256 hash of a
//     code is ever stored; the raw code exists in memory at issue
//     time and in the outgoing email, nowhere else.
//   - One live code per email address. IssueCode replaces any
//     prior record, whatever its purpose was.
//   - Codes expire after CodeTTL, are single use (a successful
//     verify deletes the record), and burn after MaxCodeAttempts
//     wrong presentations. Verification compares hashes in
//     constant time.
//   - Every failure is the one sentinel ErrInvalidCode: an
//     unknown email, a wrong purpose, an expired code, a burned
//     code, and a wrong code are indistinguishable to callers.
//   - A sign-in request may also carry a one-tap link token
//     (IssueLinkCode): 256 bits of crypto/rand, hashed at rest
//     on the same record as the code, so the link and the code
//     are two doors on one credential. Using either retires
//     both; the token never appears in a subject line, a log,
//     or storage in raw form.
//
// Codes live in memory only, behind the store lock like users and
// sessions, and are deliberately NOT written through the
// Persister: outstanding codes do not survive a restart. The
// short lifetime (10 minutes by default, a named setting) makes
// that acceptable; the worst case is a person asking for a
// fresh code after a deploy.

// Code purposes. One store serves every flow; the purpose tag on
// a record keeps a code minted for one door from opening another.
const (
	CodePurposeLogin  = "login"
	CodePurposeSignup = "signup"
	CodePurposeSetup  = "setup"
	// CodePurposeTest tags codes minted by the admin mail
	// self-test (POST /api/settings/mail/test). No verify path
	// accepts the purpose, so a test code can never sign anyone
	// in; it exists purely to prove delivery end to end.
	CodePurposeTest = "test"
)

// Code policy. Named constants, not magic numbers at call sites,
// so the whole policy reads in one place.
const (
	// CodeTTL is the shipped default for how long an issued
	// code stays valid. The live value rides the store
	// (Store.CodeTTL), seeded from this default and moved at
	// boot by the named config setting SignInCodeTTLSec (env
	// CRITIC_SIGNIN_CODE_TTL_SEC), so an operator can change
	// the lifetime and a dashboard can read it without a
	// redeploy. Every surface that states the lifetime (the
	// sign-in email, the setup page, the link refusal page)
	// formats the store's live value through ExpiryPhrase,
	// so the promise and the enforcement cannot drift.
	CodeTTL = 10 * time.Minute
	// MaxCodeAttempts is how many wrong presentations burn a code.
	MaxCodeAttempts = 5
	// CodeDigits is the code length.
	CodeDigits = 6
	// linkTokenBytes is the entropy of a one-tap sign-in link
	// token: 32 bytes (256 bits) from crypto/rand, far beyond
	// guessing and beyond the 128 bit floor, drawn and hashed
	// exactly like the codes themselves.
	linkTokenBytes = 32
)

// ErrInvalidCode is the single refusal for every code failure.
var ErrInvalidCode = errors.New("auth: invalid or expired code")

// SetCodeTTL moves the sign-in code lifetime. The server calls
// it once at boot with the configured value (config
// SignInCodeTTLSec); config validation refuses a non-positive
// configured value by name before this is reached, and a
// non-positive call here is refused too: the current value
// stays, so a bad setting can never mint already-expired codes.
func (s *Store) SetCodeTTL(d time.Duration) {
	if d <= 0 {
		return
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	s.codeTTL = d
}

// CodeTTL returns the live sign-in code lifetime: the CodeTTL
// default until SetCodeTTL moves it. A store whose field was
// never seeded (a zero Store) reads as the default too, so no
// construction path can mint codes with a zero lifetime.
func (s *Store) CodeTTL() time.Duration {
	s.mu.RLock()
	defer s.mu.RUnlock()
	return s.codeTTLValue()
}

// codeTTLValue is CodeTTL without the lock: callers already
// holding the store lock (the issue paths) read through here,
// because the RWMutex is not reentrant and a nested RLock
// under a held write Lock deadlocks.
func (s *Store) codeTTLValue() time.Duration {
	if s.codeTTL <= 0 {
		return CodeTTL
	}
	return s.codeTTL
}

// ExpiryPhrase renders a code lifetime the way the sign-in
// copy states it: whole minutes when the value is a whole
// number of minutes, otherwise whole seconds. Every surface
// that tells a person how long their code lasts (the sign-in
// email, the setup page, the link refusal page) formats the
// store's live value through here, so the stated lifetime is
// the enforced lifetime.
func ExpiryPhrase(d time.Duration) string {
	if d%time.Minute == 0 {
		if m := int(d / time.Minute); m != 1 {
			return fmt.Sprintf("%d minutes", m)
		}
		return "1 minute"
	}
	if sec := int(d / time.Second); sec != 1 {
		return fmt.Sprintf("%d seconds", sec)
	}
	return "1 second"
}

// codeRecord is one pending code for one email address. CodeHash
// is the hex SHA-256 of the code; the raw code is never stored.
// LinkHash is the hex SHA-256 of the record's one-tap sign-in
// link token, or empty when the record was issued without one
// (see IssueLinkCode). The raw token is never stored either.
type codeRecord struct {
	codeHash  string
	linkHash  string
	purpose   string
	expiresAt time.Time
	attempts  int
}

// codeStore is the small in-memory home for pending codes: a map
// by normalised email, guarded by the owning Store's lock, plus
// the reverse index from a link token's hash to the email key
// that owns the record carrying it.
type codeStore struct {
	byEmail map[string]codeRecord
	byLink  map[string]string
}

func newCodeStore() *codeStore {
	return &codeStore{
		byEmail: make(map[string]codeRecord),
		byLink:  make(map[string]string),
	}
}

// remove deletes the record for key and its link index entry,
// if any. Callers hold the store lock.
func (cs *codeStore) remove(key string) {
	if rec, ok := cs.byEmail[key]; ok && rec.linkHash != "" {
		delete(cs.byLink, rec.linkHash)
	}
	delete(cs.byEmail, key)
}

// hashCode returns the stored form of a raw code: hex SHA-256.
func hashCode(code string) string {
	sum := sha256.Sum256([]byte(code))
	return hex.EncodeToString(sum[:])
}

// newRawCode draws one 6 digit code from crypto/rand, zero padded
// so leading-zero codes keep their length.
func newRawCode() (string, error) {
	n, err := rand.Int(rand.Reader, big.NewInt(1_000_000))
	if err != nil {
		return "", fmt.Errorf("auth: drawing sign-in code: %w", err)
	}
	return fmt.Sprintf("%0*d", CodeDigits, n.Int64()), nil
}

// IssueCode generates a fresh code for email under purpose,
// replacing any live code that address already had, and returns
// the raw code for the caller to hand to the mailer. The raw code
// is never stored and never logged by this package.
func (s *Store) IssueCode(email, purpose string) (string, error) {
	code, err := newRawCode()
	if err != nil {
		return "", err
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.codes == nil {
		s.codes = newCodeStore()
	}
	key := normaliseEmail(email)
	s.codes.remove(key)
	s.codes.byEmail[key] = codeRecord{
		codeHash:  hashCode(code),
		purpose:   purpose,
		expiresAt: time.Now().UTC().Add(s.codeTTLValue()),
	}
	return code, nil
}

// IssueLinkCode issues a sign-in request carrying BOTH
// credentials: a fresh 6 digit code for manual entry and a
// high-entropy one-tap link token for the email's sign-in
// button. The token is 32 bytes of crypto/rand (256 bits),
// base64url encoded for the URL; only its SHA-256 is stored, on
// the same record as the code's hash, so the two credentials
// share one life: one live request per email, one shared
// expiry (the store's code lifetime), and using either one
// (VerifyCode or ConsumeLink)
// retires the other. Issuing a new request of any kind replaces
// the record, which retires the previous code and link together.
//
// The raw token is returned to the caller, which puts it in the
// emailed link and nowhere else. A link token is bound to the
// account through the record's email key and to this request
// through the record itself: it cannot be replayed against a
// different address or a later request.
func (s *Store) IssueLinkCode(email, purpose string) (code, token string, err error) {
	code, err = newRawCode()
	if err != nil {
		return "", "", err
	}
	raw := make([]byte, linkTokenBytes)
	if _, err := rand.Read(raw); err != nil {
		return "", "", fmt.Errorf("auth: drawing sign-in link token: %w", err)
	}
	token = base64.RawURLEncoding.EncodeToString(raw)
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.codes == nil {
		s.codes = newCodeStore()
	}
	key := normaliseEmail(email)
	s.codes.remove(key)
	linkHash := hashCode(token)
	s.codes.byEmail[key] = codeRecord{
		codeHash:  hashCode(code),
		linkHash:  linkHash,
		purpose:   purpose,
		expiresAt: time.Now().UTC().Add(s.codeTTLValue()),
	}
	s.codes.byLink[linkHash] = key
	return code, token, nil
}

// ConsumeLink redeems a one-tap sign-in link token. On success
// it returns the email and purpose the token was issued for and
// deletes the record, which also retires the paired 6 digit
// code. Every failure is ErrInvalidCode: an unknown token, an
// already used or superseded token, and an expired request are
// indistinguishable to the caller, and the consume endpoint
// answers them all with the same plain page. A token issued for
// the test purpose is refused without being consumed, matching
// the code path: a test can never sign anyone in.
func (s *Store) ConsumeLink(token string) (email, purpose string, err error) {
	if token == "" {
		return "", "", ErrInvalidCode
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.codes == nil {
		return "", "", ErrInvalidCode
	}
	linkHash := hashCode(token)
	key, ok := s.codes.byLink[linkHash]
	if !ok {
		return "", "", ErrInvalidCode
	}
	rec, ok := s.codes.byEmail[key]
	if !ok || rec.linkHash != linkHash {
		delete(s.codes.byLink, linkHash)
		return "", "", ErrInvalidCode
	}
	if !time.Now().UTC().Before(rec.expiresAt) {
		s.codes.remove(key)
		return "", "", ErrInvalidCode
	}
	if rec.purpose == CodePurposeTest {
		return "", "", ErrInvalidCode
	}
	s.codes.remove(key)
	return key, rec.purpose, nil
}

// VerifyCode checks a presented code for email and purpose. On
// success the record is deleted (single use) and nil is returned.
// Every failure returns ErrInvalidCode; a wrong code increments
// the attempt count, and the attempt that reaches MaxCodeAttempts
// burns the record. An expired record is deleted on sight.
func (s *Store) VerifyCode(email, purpose, code string) error {
	key := normaliseEmail(email)
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.codes == nil {
		return ErrInvalidCode
	}
	rec, ok := s.codes.byEmail[key]
	if !ok {
		return ErrInvalidCode
	}
	if rec.purpose != purpose {
		// A real code presented at the wrong door. Refused like
		// any other failure, but the attempt is not counted: the
		// code itself was not wrong, and burning it would punish
		// a flow mixup, not a guess.
		return ErrInvalidCode
	}
	if !time.Now().UTC().Before(rec.expiresAt) {
		s.codes.remove(key)
		s.logf("auth: code refused reason=expired purpose=%s", purpose)
		return ErrInvalidCode
	}
	if rec.attempts >= MaxCodeAttempts {
		s.codes.remove(key)
		s.logf("auth: code refused reason=burned purpose=%s", purpose)
		return ErrInvalidCode
	}
	want, derr := hex.DecodeString(rec.codeHash)
	got := sha256.Sum256([]byte(code))
	if derr != nil || subtle.ConstantTimeCompare(got[:], want) != 1 {
		rec.attempts++
		if rec.attempts >= MaxCodeAttempts {
			s.codes.remove(key)
			s.logf("auth: code burned after %d wrong attempts purpose=%s", rec.attempts, purpose)
			return ErrInvalidCode
		}
		s.codes.byEmail[key] = rec
		s.logf("auth: code refused reason=wrong_code purpose=%s attempts=%d", purpose, rec.attempts)
		return ErrInvalidCode
	}
	s.codes.remove(key)
	return nil
}

// HasLiveCode reports whether email currently has a pending code.
// It exists for wiring checks and tests; handlers must not use it
// to shape a response (that would leak code existence).
func (s *Store) HasLiveCode(email string) bool {
	s.mu.RLock()
	defer s.mu.RUnlock()
	if s.codes == nil {
		return false
	}
	_, ok := s.codes.byEmail[normaliseEmail(email)]
	return ok
}
