// Package store defines the persistence seams for the Critic Workbench
// and a Phase 0 in-memory implementation of them.
//
// Every record carries an Owner and every read is owner scoped: a query
// for one owner never returns another owner's records, and a cross-owner
// lookup by ID returns not found rather than leaking that the record
// exists. All validation fails closed.
package store

import (
	"errors"
)

// FormatVersion is the current version of every record format in this
// package. Records carry it so future versions can read old data.
const FormatVersion = 1

// RunStore is the seam for run records. All reads take an owner.
type RunStore interface {
	CreateRun(run Run) (Run, error)
	GetRun(owner, id string) (Run, error)
	ListRuns(owner string) []Run
	UpdateRun(owner, id, status string, progress int) (Run, error)
}

// FindingStore is the seam for findings. All reads take an owner.
type FindingStore interface {
	AddFinding(f Finding) (Finding, error)
	ListFindings(owner, runID string) []Finding
	GetFinding(owner, id string) (Finding, error)
}

// TokenLogStore is the seam for token accounting. All reads take an owner.
type TokenLogStore interface {
	AddTokenLog(log TokenLog) error
	ListTokenLogs(owner, runID string) []TokenLog
	TokenTotals(owner, runID string) (input int, output int)
}

// Store is the combined seam a caller can depend on.
type Store interface {
	RunStore
	FindingStore
	TokenLogStore
}

// Sentinel errors.
var (
	ErrNotFound      = errors.New("store: not found")
	ErrInvalidOwner  = errors.New("store: invalid owner")
	ErrInvalidRecord = errors.New("store: invalid record")
	ErrDuplicate     = errors.New("store: duplicate id")
)
