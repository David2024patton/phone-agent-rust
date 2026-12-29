package persist

// The user data record shapes (activity log entries and
// website registry rows), moved here from the account
// family's files when the persistence plumbing consolidated
// into this module: the DTO discipline is unchanged
// (explicit tags, a SurrealID shadow field that soaks up
// the record id SurrealDB injects on read).

import "time"

// ActivityRecord is the stored shape of one activity entry
// in ccw_activity.
type ActivityRecord struct {
	SurrealID string    `json:"id,omitempty"`
	ID        string    `json:"ID"`
	UserID    string    `json:"UserID"`
	Kind      string    `json:"Kind"`
	Detail    string    `json:"Detail"`
	AtUTC     time.Time `json:"AtUTC"`
	DateET    string    `json:"DateET"`
}

// WebsiteRecord is the stored shape of one website registry
// row in ccw_website.
type WebsiteRecord struct {
	SurrealID string    `json:"id,omitempty"`
	UserID    string    `json:"UserID"`
	Domain    string    `json:"Domain"`
	FirstSeen time.Time `json:"FirstSeen"`
	LastSeen  time.Time `json:"LastSeen"`
	Runs      int       `json:"Runs"`
	Uploads   int       `json:"Uploads"`
}
