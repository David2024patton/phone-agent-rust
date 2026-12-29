package runexec

// Extra recipients for run results emails (David's order
// 2026-11-14: "Have it send you an email too."). The run
// owner's own email stays the primary send with the
// exactly-one stamp, exactly as before. On top of that, a
// server-wide list of extra addresses, stored as one global
// settings record, receives the same rendered email in its
// own send after the owner's:
//
//	GET /api/admin/result-email-recipients   the stored list
//	PUT /api/admin/result-email-recipients   replace the list
//
// Both doors are admin-only, behind the same requireAdmin
// gate as every /api/admin door. The list is data, read
// fresh at send time: an empty list is the pre-1.6.1
// behavior, and the list changes with no restart. An extra
// send failing is a diag refusal line, never a failed run
// and never a second owner email; every extra send is
// logged with its recipient and run id, so delivery is
// provable from the logs.

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"net/mail"
	"strings"
	"time"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/secrets"
	"criticworkbench/internal/surrealdb"
	"criticworkbench/internal/webapi"
)

// resultEmailRecipientsSettingKey is the ccw_setting key of
// the extra recipients record, in the global scope, beside
// the judge route switch record.
const resultEmailRecipientsSettingKey = "result_email_recipients"

// maxExtraResultRecipients caps the list so a typo cannot
// turn a results email into a broadcast. Ten is far above
// any real operator list.
const maxExtraResultRecipients = 10

// resultEmailRecords is the settings store behind the
// extra recipients record, wired by AttachResultEmail.
var resultEmailRecords secrets.RecordStore

// resultEmailRecipientsRecordID is the settings record id.
func resultEmailRecipientsRecordID() string {
	return secrets.ScopeGlobal + "--" + resultEmailRecipientsSettingKey
}

// AttachResultEmail wires the settings store the extra
// recipients record lives in, mirroring attachJudgeRoute.
func AttachResultEmail(cfg config.Config, log *diag.Logger) {
	if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
		log.Warn("workbench", "result_email_off", "no workbench database configured; results emails go to run owners only")
		return
	}
	client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
	if err != nil {
		log.Error("workbench", "result_email_unavailable", "workbench database configured but the client could not be built; results emails go to run owners only", "error", err.Error())
		return
	}
	resultEmailRecords = client
	log.Verdict("workbench", "result_email_on", "extra results recipients storage is configured")
}

// normalizeRecipients validates and cleans a candidate
// list: every entry must be one plain email address,
// entries are trimmed, duplicates drop out keeping the
// first spelling, and the cap is enforced. The returned
// error names the first offending entry in plain words.
func normalizeRecipients(list []string) ([]string, error) {
	out := make([]string, 0, len(list))
	seen := map[string]bool{}
	for _, raw := range list {
		entry := strings.TrimSpace(raw)
		if entry == "" {
			continue
		}
		addr, err := mail.ParseAddress(entry)
		if err != nil || addr.Address != entry {
			return nil, errors.New("not an email address: " + entry)
		}
		lower := strings.ToLower(entry)
		if seen[lower] {
			continue
		}
		seen[lower] = true
		out = append(out, entry)
	}
	if len(out) > maxExtraResultRecipients {
		return nil, errors.New("too many extra recipients: the list holds at most 10")
	}
	return out, nil
}

// extraResultRecipients reads the stored list at send
// time. Any storage trouble reads as an empty list with a
// diag line: the owner's email is never held hostage to
// the extra list.
func (e *Engine) ExtraResultRecipients(ctx context.Context) []string {
	if resultEmailRecords == nil {
		return nil
	}
	raw, found, err := resultEmailRecords.Get(ctx, secrets.Table, resultEmailRecipientsRecordID())
	if err != nil {
		e.log.Refuse("settings", "result_email_recipients_read_failed", "extra results recipients could not be read; sending to the run owner only", "error", err.Error())
		return nil
	}
	if !found {
		return nil
	}
	var rec secrets.RecordShape
	if err := json.Unmarshal(raw, &rec); err != nil || rec.Value == "" {
		e.log.Refuse("settings", "result_email_recipients_read_failed", "extra results recipients record did not decode; sending to the run owner only")
		return nil
	}
	var payload struct {
		Recipients []string `json:"recipients"`
	}
	if err := json.Unmarshal([]byte(rec.Value), &payload); err != nil {
		e.log.Refuse("settings", "result_email_recipients_read_failed", "extra results recipients record did not decode; sending to the run owner only")
		return nil
	}
	clean, err := normalizeRecipients(payload.Recipients)
	if err != nil {
		e.log.Refuse("settings", "result_email_recipients_read_failed", "extra results recipients record holds a bad entry; sending to the run owner only", "error", err.Error())
		return nil
	}
	return clean
}

// saveExtraResultRecipients validates and stores the list,
// and reports the change on the diag channel with the count
// and the acting user.
func (e *Engine) saveExtraResultRecipients(ctx context.Context, list []string, byUserID string) ([]string, error) {
	clean, err := normalizeRecipients(list)
	if err != nil {
		return nil, err
	}
	if resultEmailRecords == nil {
		return nil, errors.New("extra recipients storage is not configured on this server")
	}
	payload, err := json.Marshal(struct {
		Recipients []string `json:"recipients"`
	}{Recipients: clean})
	if err != nil {
		return nil, err
	}
	rec := secrets.RecordShape{
		ID:            resultEmailRecipientsRecordID(),
		Scope:         secrets.ScopeGlobal,
		Key:           resultEmailRecipientsSettingKey,
		Value:         string(payload),
		UpdatedBy:     byUserID,
		UpdatedAt:     time.Now().UTC(),
		FormatVersion: 1,
	}
	if err := resultEmailRecords.Put(ctx, secrets.Table, rec.ID, rec); err != nil {
		return nil, err
	}
	e.log.Verdict("settings", "result_email_recipients_changed", "extra results email recipients updated", "count", len(clean), "by_user_id", byUserID)
	return clean, nil
}

// resolveResultRecipients orders one run's sends: the
// owner's address first, then the extras in list order,
// with the owner's own address and duplicates removed
// from the extras so nobody gets the same email twice.
func resolveResultRecipients(ownerEmail string, extras []string) []string {
	out := []string{ownerEmail}
	seen := map[string]bool{strings.ToLower(strings.TrimSpace(ownerEmail)): true}
	for _, extra := range extras {
		lower := strings.ToLower(strings.TrimSpace(extra))
		if lower == "" || seen[lower] {
			continue
		}
		seen[lower] = true
		out = append(out, extra)
	}
	return out
}

// --- Admin doors -------------------------------------------

// handleGetResultEmailRecipients answers the stored extra
// recipients list. Admin only, like every /api/admin door.
func (e *Engine) HandleGetResultEmailRecipients(w http.ResponseWriter, r *http.Request) {
	if _, ok := e.h().RequireAdmin(w, r); !ok {
		return
	}
	list := e.ExtraResultRecipients(r.Context())
	if list == nil {
		list = []string{}
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"recipients": list})
}

// handlePutResultEmailRecipients replaces the list after
// validating every entry, refusing plainly on a bad one.
func (e *Engine) HandlePutResultEmailRecipients(w http.ResponseWriter, r *http.Request) {
	admin, ok := e.h().RequireAdmin(w, r)
	if !ok {
		return
	}
	var body struct {
		Recipients []string `json:"recipients"`
	}
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<20)).Decode(&body); err != nil {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "bad request")
		return
	}
	if resultEmailRecords == nil {
		webapi.WriteAPIError(w, http.StatusServiceUnavailable, "", "extra recipients storage is not configured on this server")
		return
	}
	saved, err := e.saveExtraResultRecipients(r.Context(), body.Recipients, admin.ID)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", err.Error())
		return
	}
	e.h().LogActivity(admin.ID, "result_email_recipients_set", "extra results email recipients updated")
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"recipients": saved})
}

// SwapResultEmailRecords replaces the recipients record
// store and returns the previous one. It exists for tests
// that drive the recipients doors from outside the package.
func SwapResultEmailRecords(rec secrets.RecordStore) secrets.RecordStore {
	prev := resultEmailRecords
	resultEmailRecords = rec
	return prev
}
