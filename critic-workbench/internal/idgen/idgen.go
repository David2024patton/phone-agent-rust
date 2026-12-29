// Package idgen mints the workbench's prefixed record IDs
// (modularity lane, Lane 8, Critic 8): one helper every
// module shares instead of the copy the flat package's
// callers all reached into package main for. The shape is
// unchanged: prefix, UTC nanoseconds, and a random suffix
// (a process counter when the random source fails).
package idgen

import (
	"crypto/rand"
	"encoding/hex"
	"fmt"
	"strconv"
	"sync/atomic"
	"time"
)

var counter atomic.Uint64

// NewPrefixedID returns a fresh ID under the given prefix.
func NewPrefixedID(prefix string) string {
	var b [8]byte
	suffix := ""
	if _, err := rand.Read(b[:]); err == nil {
		suffix = hex.EncodeToString(b[:])
	} else {
		suffix = strconv.FormatUint(counter.Add(1), 10)
	}
	return fmt.Sprintf("%s-%d-%s", prefix, time.Now().UTC().UnixNano(), suffix)
}
