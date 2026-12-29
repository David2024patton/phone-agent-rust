// Package ghreview is the GitHub pull request review client
// for the Critic Workbench (TODO T-H.22, wave 5a): a finished
// diff run posts ONE review on the pull request it judged, a
// walkthrough summary plus inline comments anchored to diff
// lines, and re-pushes update the standing summary comment
// instead of piling up new ones.
//
// The client is transport only, built like internal/ghwrite:
// it holds no credential of its own. Every call resolves its
// token through the injected TokenSource, which in production
// is the READ GitHub App's installation minter (the app that
// already reads the code; once it holds Pull requests write,
// the same installation token posts reviews). The results
// app's minter is never referenced here: the T-H.14 wall
// stands, a token that writes results never reviews code and
// a token that reviews code never files results.
//
// The workbench advises, it does not gate: the only review
// event this package can send is COMMENT. APPROVE and
// REQUEST_CHANGES are refused at the client boundary, never
// sent, so no caller can turn a critic verdict into a merge
// block by accident.
package ghreview

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"strings"
	"time"
)

// DefaultBaseURL is the GitHub API root. Client.Base is a
// field so tests can point the client at a local server.
const DefaultBaseURL = "https://api.github.com"

// EventComment is the only review event in v1.
const EventComment = "COMMENT"

// maxErrorMessage caps the GitHub message carried by an
// APIError: enough to act on, never a full body dump.
const maxErrorMessage = 300

// TokenSource resolves a live installation token for one
// installation id. In production it is
// ghapp.Minter.TokenForInstallation on the read app.
type TokenSource func(ctx context.Context, installationID int64) (string, error)

// ReviewComment is one inline comment on a pull request
// review, anchored to a line on the RIGHT (new) side of the
// diff at the review's commit.
type ReviewComment struct {
	Path string `json:"path"`
	Line int    `json:"line"`
	Side string `json:"side"`
	Body string `json:"body"`
}

// ReviewRequest is one review to post: the summary body, the
// head commit the comments anchor to, and the inline comments.
// RunID feeds the summary marker (see Marker): every summary
// this package posts carries it, so a later pass can find and
// update its own comment instead of posting a second one.
type ReviewRequest struct {
	Owner     string
	Repo      string
	Number    int
	CommitSHA string
	Summary   string
	Comments  []ReviewComment
	Event     string
	RunID     string
}

// APIError is a refused GitHub call: the status code and
// GitHub's own message field, capped. It never carries a
// token or a response body beyond that one field.
type APIError struct {
	StatusCode int
	Message    string
}

func (e *APIError) Error() string {
	if e.Message == "" {
		return fmt.Sprintf("ghreview: github answered status %d", e.StatusCode)
	}
	return fmt.Sprintf("ghreview: github answered status %d: %s", e.StatusCode, e.Message)
}

// IsAPIError reports whether err is (or wraps) an *APIError
// with the given status code.
func IsAPIError(err error, status int) bool {
	var target *APIError
	return errors.As(err, &target) && target.StatusCode == status
}

// Marker is the HTML comment line placed at the top of every
// summary this package posts. It names the run that produced
// the summary, so UpdateSummary can find the workbench's own
// standing comment on a pull request.
func Marker(runID string) string {
	return "<!-- critic-workbench:run=" + runID + " -->"
}

// markerPrefix identifies any workbench summary comment,
// whatever run wrote it: a re-push judged by a newer run
// still updates the one standing summary instead of adding
// a second.
const markerPrefix = "<!-- critic-workbench:run="

// WithMarker prepends the run marker to a summary body. A
// body that already carries a workbench marker is returned
// unchanged, so callers can never stack markers.
func WithMarker(runID, body string) string {
	if strings.Contains(body, markerPrefix) {
		return body
	}
	if strings.TrimSpace(body) == "" {
		return Marker(runID)
	}
	return Marker(runID) + "\n\n" + body
}

// Client is a pull request review client bound to one API
// base and one token source.
type Client struct {
	Base        string // API root, no trailing slash
	TokenSource TokenSource
	HTTP        *http.Client
}

// NewClient builds a Client. base empty selects DefaultBaseURL.
func NewClient(base string, src TokenSource) *Client {
	if strings.TrimSpace(base) == "" {
		base = DefaultBaseURL
	}
	return &Client{Base: strings.TrimRight(base, "/"), TokenSource: src}
}

func (c *Client) httpClient() *http.Client {
	if c.HTTP != nil {
		return c.HTTP
	}
	return &http.Client{Timeout: 30 * time.Second}
}

// do performs one JSON call for one installation. A non-2xx
// status becomes an *APIError carrying the status and
// GitHub's message field only.
func (c *Client) do(ctx context.Context, installationID int64, method, path string, in any, out any) (int, error) {
	if c.TokenSource == nil {
		return 0, errors.New("ghreview: no token source configured")
	}
	token, err := c.TokenSource(ctx, installationID)
	if err != nil {
		return 0, fmt.Errorf("ghreview: resolving the installation token: %w", err)
	}
	if token == "" {
		return 0, errors.New("ghreview: the token source returned an empty token")
	}
	var body io.Reader
	if in != nil {
		raw, merr := json.Marshal(in)
		if merr != nil {
			return 0, merr
		}
		body = bytes.NewReader(raw)
	}
	req, err := http.NewRequestWithContext(ctx, method, c.Base+path, body)
	if err != nil {
		return 0, err
	}
	req.Header.Set("Authorization", "Bearer "+token)
	req.Header.Set("Accept", "application/vnd.github+json")
	req.Header.Set("Content-Type", "application/json")
	req.Header.Set("User-Agent", "cortex-critic-workbench/1")
	req.Header.Set("X-GitHub-Api-Version", "2022-11-28")
	resp, err := c.httpClient().Do(req)
	if err != nil {
		return 0, fmt.Errorf("ghreview: %s %s: %w", method, path, err)
	}
	defer resp.Body.Close()
	raw, err := io.ReadAll(io.LimitReader(resp.Body, 4<<20))
	if err != nil {
		return resp.StatusCode, err
	}
	if resp.StatusCode < 200 || resp.StatusCode > 299 {
		var e struct {
			Message string `json:"message"`
		}
		_ = json.Unmarshal(raw, &e)
		msg := strings.TrimSpace(e.Message)
		if len(msg) > maxErrorMessage {
			msg = msg[:maxErrorMessage]
		}
		return resp.StatusCode, &APIError{StatusCode: resp.StatusCode, Message: msg}
	}
	if out != nil {
		if err := json.Unmarshal(raw, out); err != nil {
			return resp.StatusCode, fmt.Errorf("ghreview: %s %s: unreadable response", method, path)
		}
	}
	return resp.StatusCode, nil
}

// reviewWire is the JSON body of the create-review call.
type reviewWire struct {
	CommitID string          `json:"commit_id"`
	Body     string          `json:"body"`
	Event    string          `json:"event"`
	Comments []ReviewComment `json:"comments"`
}

// PostReview posts one review on the pull request and returns
// the created review's id. The event is COMMENT, always: an
// explicit Event naming anything else is refused, never sent.
// The summary body carries the run marker, prepended here so
// no caller can forget it. A comment with an empty Side is
// sent as RIGHT, the new side of the diff.
func (c *Client) PostReview(ctx context.Context, installationID int64, req ReviewRequest) (int64, error) {
	if req.Owner == "" || req.Repo == "" || req.Number <= 0 {
		return 0, errors.New("ghreview: a review needs an owner, a repo, and a positive pull request number")
	}
	if strings.TrimSpace(req.CommitSHA) == "" {
		return 0, errors.New("ghreview: a review needs the head commit its comments anchor to")
	}
	event := req.Event
	if event == "" {
		event = EventComment
	}
	if event != EventComment {
		return 0, fmt.Errorf("ghreview: review event %q is refused: the workbench advises, it does not gate (COMMENT only)", req.Event)
	}
	comments := make([]ReviewComment, 0, len(req.Comments))
	for _, cm := range req.Comments {
		if cm.Side == "" {
			cm.Side = "RIGHT"
		}
		comments = append(comments, cm)
	}
	wire := reviewWire{
		CommitID: req.CommitSHA,
		Body:     WithMarker(req.RunID, req.Summary),
		Event:    EventComment,
		Comments: comments,
	}
	path := fmt.Sprintf("/repos/%s/%s/pulls/%d/reviews", req.Owner, req.Repo, req.Number)
	var out struct {
		ID int64 `json:"id"`
	}
	if _, err := c.do(ctx, installationID, http.MethodPost, path, wire, &out); err != nil {
		return 0, err
	}
	if out.ID <= 0 {
		return 0, errors.New("ghreview: the create review response carried no review id")
	}
	return out.ID, nil
}

// issueComment is the slice of a pull request conversation
// comment this package reads: its id and its body.
type issueComment struct {
	ID   int64  `json:"id"`
	Body string `json:"body"`
}

// UpdateSummary makes the pull request's standing workbench
// summary say summary: it lists the pull request's issue
// comments, finds the workbench's own summary comment (the
// exact run marker first, then any workbench marker, because
// a re-push judged by a newer run still owns the one
// standing summary), PATCHes that comment when found, and
// POSTs a new issue comment when none exists. It returns the
// summary comment's id and whether it was created.
func (c *Client) UpdateSummary(ctx context.Context, installationID int64, owner, repo string, number int, runID, summary string) (commentID int64, created bool, err error) {
	if owner == "" || repo == "" || number <= 0 {
		return 0, false, errors.New("ghreview: a summary update needs an owner, a repo, and a positive pull request number")
	}
	listPath := fmt.Sprintf("/repos/%s/%s/issues/%d/comments?per_page=100", owner, repo, number)
	var comments []issueComment
	if _, err := c.do(ctx, installationID, http.MethodGet, listPath, nil, &comments); err != nil {
		return 0, false, err
	}
	body := WithMarker(runID, summary)
	var fallback *issueComment
	for i := range comments {
		if strings.Contains(comments[i].Body, Marker(runID)) {
			fallback = &comments[i]
			break
		}
		if fallback == nil && strings.Contains(comments[i].Body, markerPrefix) {
			fallback = &comments[i]
		}
	}
	if fallback != nil {
		patchPath := fmt.Sprintf("/repos/%s/%s/issues/comments/%d", owner, repo, fallback.ID)
		var out issueComment
		if _, err := c.do(ctx, installationID, http.MethodPatch, patchPath, map[string]string{"body": body}, &out); err != nil {
			return 0, false, err
		}
		return fallback.ID, false, nil
	}
	postPath := fmt.Sprintf("/repos/%s/%s/issues/%d/comments", owner, repo, number)
	var out issueComment
	if _, err := c.do(ctx, installationID, http.MethodPost, postPath, map[string]string{"body": body}, &out); err != nil {
		return 0, false, err
	}
	if out.ID <= 0 {
		return 0, false, errors.New("ghreview: the create comment response carried no comment id")
	}
	return out.ID, true, nil
}
