// Package auth provides gated, role based access for the Critic Workbench.
//
// Phase 0 scope: in-memory store only. Persistence arrives behind the
// same Store type in a later phase. Every check fails closed: unknown,
// expired, unapproved, or malformed input is refused, never defaulted in.
//
// Password hashing is PBKDF2-HMAC-SHA256 from the standard library only
// (crypto/hmac, crypto/sha256, crypto/rand, crypto/subtle). No external
// dependency is required, so go.mod stays untouched.
package auth

import (
	"crypto/hmac"
	"crypto/rand"
	"crypto/sha256"
	"crypto/subtle"
	"encoding/base64"
	"encoding/binary"
	"errors"
	"fmt"
	"strconv"
	"strings"
)

// Password hash format, versioned so a future algorithm can be told apart:
//
//	pbkdf2-sha256$<iterations>$<base64 salt>$<base64 derived key>
const (
	hashAlg        = "pbkdf2-sha256"
	hashIterations = 600000
	hashSaltBytes  = 16
	hashKeyBytes   = 32
	// MinPasswordLen is the shortest password CreateUser and
	// ChangePassword will accept.
	MinPasswordLen = 8
)

// ErrShortPassword is returned when a password is below MinPasswordLen.
var ErrShortPassword = errors.New("auth: password too short")

// pbkdf2SHA256 is a self contained PBKDF2 (RFC 2898) with HMAC-SHA256
// as the PRF. It exists so this module needs only the standard library.
func pbkdf2SHA256(password, salt []byte, iter, keyLen int) []byte {
	if iter < 1 {
		iter = 1
	}
	prf := hmac.New(sha256.New, password)
	hashLen := prf.Size()
	numBlocks := (keyLen + hashLen - 1) / hashLen
	var dk []byte
	var block [4]byte
	for blk := 1; blk <= numBlocks; blk++ {
		prf.Reset()
		_, _ = prf.Write(salt)
		binary.BigEndian.PutUint32(block[:], uint32(blk))
		_, _ = prf.Write(block[:])
		u := prf.Sum(nil)
		t := make([]byte, len(u))
		copy(t, u)
		for n := 1; n < iter; n++ {
			prf.Reset()
			_, _ = prf.Write(u)
			u = prf.Sum(nil)
			for i := range t {
				t[i] ^= u[i]
			}
		}
		dk = append(dk, t...)
	}
	return dk[:keyLen]
}

// HashPassword returns a salted PBKDF2-HMAC-SHA256 hash of password in
// the versioned string format documented above.
func HashPassword(password string) (string, error) {
	if len(password) < MinPasswordLen {
		return "", ErrShortPassword
	}
	salt := make([]byte, hashSaltBytes)
	if _, err := rand.Read(salt); err != nil {
		return "", fmt.Errorf("auth: read salt randomness: %w", err)
	}
	dk := pbkdf2SHA256([]byte(password), salt, hashIterations, hashKeyBytes)
	return strings.Join([]string{
		hashAlg,
		strconv.Itoa(hashIterations),
		base64.RawStdEncoding.EncodeToString(salt),
		base64.RawStdEncoding.EncodeToString(dk),
	}, "$"), nil
}

// CheckPassword reports whether password matches a hash produced by
// HashPassword. Any malformed hash returns false. The comparison is
// constant time.
func CheckPassword(hash, password string) bool {
	parts := strings.Split(hash, "$")
	if len(parts) != 4 || parts[0] != hashAlg {
		return false
	}
	iter, err := strconv.Atoi(parts[1])
	if err != nil || iter < 1 || iter > 10000000 {
		return false
	}
	salt, err := base64.RawStdEncoding.DecodeString(parts[2])
	if err != nil || len(salt) == 0 {
		return false
	}
	want, err := base64.RawStdEncoding.DecodeString(parts[3])
	if err != nil || len(want) == 0 {
		return false
	}
	got := pbkdf2SHA256([]byte(password), salt, iter, len(want))
	return subtle.ConstantTimeCompare(got, want) == 1
}

// dummyHash is a real PBKDF2 hash of random throwaway material,
// built once at package init. Authenticate verifies the supplied
// password against it when the email is unknown, so an unknown
// account costs the same PBKDF2 work as a known one and response
// timing cannot reveal which emails have accounts (re-audit
// finding 10). The check result is always discarded by the caller:
// an unknown email never authenticates, even if a supplied password
// somehow matched the dummy material.
//
// The dummy is derived with hashIterations at init, so its cost
// tracks the current iteration count automatically: raise the
// constant and rebuild, and verifying against the dummy costs
// exactly as much as verifying against a freshly hashed real
// password. No separate dummy cost has to be kept in sync by hand.
var dummyHash = newDummyHash()

// newDummyHash derives the dummy hash directly with pbkdf2SHA256,
// bypassing HashPassword's length rule so init has no error path:
// whatever the random reads return, the result is a well formed
// hash at the current iteration count whose verification runs the
// full derivation.
func newDummyHash() string {
	salt := make([]byte, hashSaltBytes)
	_, _ = rand.Read(salt)
	secret := make([]byte, 32)
	_, _ = rand.Read(secret)
	dk := pbkdf2SHA256(secret, salt, hashIterations, hashKeyBytes)
	return strings.Join([]string{
		hashAlg,
		strconv.Itoa(hashIterations),
		base64.RawStdEncoding.EncodeToString(salt),
		base64.RawStdEncoding.EncodeToString(dk),
	}, "$")
}

// dummyPasswordHash returns the package dummy hash that
// Authenticate uses to keep unknown-email refusals at constant
// work.
func dummyPasswordHash() string { return dummyHash }
