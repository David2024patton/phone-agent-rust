package surrealdb

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"strings"
	"time"

	"criticworkbench/internal/diag"
)

// Module name used on every diagnostic event this package emits.
const module = "surrealdb"

// maxBodySnippet bounds how much of a response body may appear in
// an error string. Errors never carry credentials or record
// contents; the snippet is the server's own error text only.
const maxBodySnippet = 200

// maxResponseBytes bounds a single response read so a misbehaving
// server cannot exhaust memory through this client.
const maxResponseBytes = 8 << 20

// Client talks to one SurrealDB database over the /key REST
// contract described in the package doc. It is safe for concurrent
// use. Construct it with New.
type Client struct {
	base string
	ns   string
	db   string
	user string
	pass string
	http *http.Client
	log  *diag.Logger
}

// New returns a Client for the SurrealDB instance at baseURL, in
// the given namespace and database, authenticated with user and
// pass. baseURL, namespace, database, and user are all required,
// and because a user is required a password is required with it.
// The log may be nil, in which case failures are returned but not
// emitted to the diagnostic channel; note diag.Logger methods are
// not nil-safe, so the client guards every emit.
func New(baseURL, namespace, database, user, pass string, log *diag.Logger) (*Client, error) {
	base := strings.TrimRight(strings.TrimSpace(baseURL), "/")
	switch {
	case base == "":
		return nil, errors.New("surrealdb: base URL is required")
	case strings.TrimSpace(namespace) == "":
		return nil, errors.New("surrealdb: namespace is required")
	case strings.TrimSpace(database) == "":
		return nil, errors.New("surrealdb: database is required")
	case strings.TrimSpace(user) == "":
		return nil, errors.New("surrealdb: user is required")
	case pass == "":
		return nil, errors.New("surrealdb: password is required")
	}
	return &Client{
		base: base,
		ns:   namespace,
		db:   database,
		user: user,
		pass: pass,
		http: &http.Client{Timeout: 10 * time.Second},
		log:  log,
	}, nil
}

// envelope is the SurrealDB v2 response shape: a one-element array
// whose entry carries the result, a status string, and timing.
type envelope struct {
	Result json.RawMessage `json:"result"`
	Status string          `json:"status"`
	Time   string          `json:"time"`
}

// Put creates or replaces the record with the given id in table.
// The record is sent as the JSON request body. Success requires an
// HTTP 200 response whose envelope status is "OK".
func (c *Client) Put(ctx context.Context, table, id string, record any) error {
	body, err := json.Marshal(record)
	if err != nil {
		return c.fail("put", table, fmt.Errorf("surrealdb: encode record: %w", err))
	}
	if _, err := c.do(ctx, "put", http.MethodPut, table, id, body); err != nil {
		return err
	}
	return nil
}

// GetAll returns every record in table as raw JSON elements, in
// the order the server returned them. A table with no records
// yields an empty slice and no error.
func (c *Client) GetAll(ctx context.Context, table string) ([]json.RawMessage, error) {
	env, err := c.do(ctx, "get_all", http.MethodGet, table, "", nil)
	if err != nil {
		return nil, err
	}
	if len(env.Result) == 0 || string(env.Result) == "null" {
		return []json.RawMessage{}, nil
	}
	var records []json.RawMessage
	if err := json.Unmarshal(env.Result, &records); err != nil {
		return nil, c.fail("get_all", table,
			fmt.Errorf("surrealdb: decode result list: %w", err))
	}
	if records == nil {
		records = []json.RawMessage{}
	}
	return records, nil
}

// GetAllPaged returns every record in table, paging with the
// start and limit parameters the /key endpoint accepts.
// Without them the server returns at most 100 records per
// read, so a plain GetAll silently truncates any larger table
// (measured live 2026-11-07: 427 finding records in the table,
// 100 returned, and a boot hydration built on the short read
// lost four of five critics' findings from every run view).
// Paging stops at the first short page; a page size of 500
// keeps each response far under the response byte cap.
func (c *Client) GetAllPaged(ctx context.Context, table string) ([]json.RawMessage, error) {
	const pageSize = 500
	var out []json.RawMessage
	for start := 0; ; start += pageSize {
		query := fmt.Sprintf("start=%d&limit=%d", start, pageSize)
		env, err := c.doQuery(ctx, "get_all_paged", http.MethodGet, table, "", query, nil)
		if err != nil {
			return nil, err
		}
		if len(env.Result) == 0 || string(env.Result) == "null" {
			break
		}
		var records []json.RawMessage
		if err := json.Unmarshal(env.Result, &records); err != nil {
			return nil, c.fail("get_all_paged", table,
				fmt.Errorf("surrealdb: decode result list: %w", err))
		}
		out = append(out, records...)
		if len(records) < pageSize {
			break
		}
	}
	if out == nil {
		out = []json.RawMessage{}
	}
	return out, nil
}

// Get returns the single record with the given id in table, as raw
// JSON. The boolean reports whether the record exists: a missing
// record is an empty result list with status OK, not an error.
// Get exists because GetAll reads a whole table into one response
// bounded by maxResponseBytes; callers that know the record id
// (chunked upload parts, for one) must be able to read one record
// at a time so a large logical record spread over many physical
// records never needs a whole-table response.
func (c *Client) Get(ctx context.Context, table, id string) (json.RawMessage, bool, error) {
	env, err := c.do(ctx, "get", http.MethodGet, table, id, nil)
	if err != nil {
		return nil, false, err
	}
	if len(env.Result) == 0 || string(env.Result) == "null" {
		return nil, false, nil
	}
	var records []json.RawMessage
	if err := json.Unmarshal(env.Result, &records); err != nil {
		return nil, false, c.fail("get", table,
			fmt.Errorf("surrealdb: decode result list: %w", err))
	}
	if len(records) == 0 {
		return nil, false, nil
	}
	return records[0], true, nil
}

// Delete removes the record with the given id from table. Success
// requires an HTTP 2xx response whose envelope status is "OK".
func (c *Client) Delete(ctx context.Context, table, id string) error {
	if _, err := c.do(ctx, "delete", http.MethodDelete, table, id, nil); err != nil {
		return err
	}
	return nil
}

// do performs one /key request and validates the envelope. The op
// and table arguments are diagnostic labels only; they never carry
// record data.
func (c *Client) do(ctx context.Context, op, method, table, id string, body []byte) (envelope, error) {
	return c.doQuery(ctx, op, method, table, id, "", body)
}

// doQuery is do with an optional raw query string (already
// encoded by the caller), used by GetAllPaged to page a table
// past the server's default 100-record page.
func (c *Client) doQuery(ctx context.Context, op, method, table, id, query string, body []byte) (envelope, error) {
	path := "/key/" + table
	if id != "" {
		path += "/" + url.PathEscape(id)
	}
	if query != "" {
		path += "?" + query
	}
	var reader io.Reader
	if body != nil {
		reader = bytes.NewReader(body)
	}
	req, err := http.NewRequestWithContext(ctx, method, c.base+path, reader)
	if err != nil {
		return envelope{}, c.fail(op, table, fmt.Errorf("surrealdb: build request: %w", err))
	}
	req.Header.Set("Surreal-NS", c.ns)
	req.Header.Set("Surreal-DB", c.db)
	req.Header.Set("Accept", "application/json")
	if body != nil {
		req.Header.Set("Content-Type", "application/json")
	}
	req.SetBasicAuth(c.user, c.pass)

	resp, err := c.http.Do(req)
	if err != nil {
		return envelope{}, c.fail(op, table, fmt.Errorf("surrealdb: request failed: %w", err))
	}
	defer resp.Body.Close()
	raw, err := io.ReadAll(io.LimitReader(resp.Body, maxResponseBytes))
	if err != nil {
		return envelope{}, c.fail(op, table, fmt.Errorf("surrealdb: read response: %w", err))
	}
	if resp.StatusCode < 200 || resp.StatusCode > 299 {
		return envelope{}, c.fail(op, table, fmt.Errorf(
			"surrealdb: HTTP %d: %s", resp.StatusCode, snippet(raw)))
	}
	var envelopes []envelope
	if err := json.Unmarshal(raw, &envelopes); err != nil {
		return envelope{}, c.fail(op, table, fmt.Errorf(
			"surrealdb: HTTP %d: undecodable envelope: %s",
			resp.StatusCode, snippet(raw)))
	}
	if len(envelopes) == 0 {
		return envelope{}, c.fail(op, table, fmt.Errorf(
			"surrealdb: HTTP %d: empty envelope: %s",
			resp.StatusCode, snippet(raw)))
	}
	env := envelopes[0]
	if env.Status != "OK" {
		return envelope{}, c.fail(op, table, fmt.Errorf(
			"surrealdb: HTTP %d: status %q: %s",
			resp.StatusCode, env.Status, snippet(raw)))
	}
	return env, nil
}

// snippet returns at most maxBodySnippet characters of a response
// body, for inclusion in an error string.
func snippet(raw []byte) string {
	text := strings.TrimSpace(string(raw))
	if len(text) > maxBodySnippet {
		return text[:maxBodySnippet]
	}
	return text
}

// fail emits the refusal for a failed request (guarded: diag
// methods panic on a nil Logger) and returns the error unchanged.
func (c *Client) fail(op, table string, err error) error {
	if c.log != nil {
		c.log.Refuse(module, "request_failed",
			"surrealdb request failed", "table", table, "op", op)
	}
	return err
}
