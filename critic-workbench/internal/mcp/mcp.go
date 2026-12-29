// Package mcp serves the Model Context Protocol (streamable HTTP,
// JSON-RPC 2.0) for the Cortex Critic Workbench, so AI agents can call
// workbench tools with the same identity a human user has.
//
// Module: mcp
// Every request is authenticated BEFORE any JSON-RPC processing: the
// injected Authenticator turns the request (a bearer session token
// from the site login, or a per-user API key) into a Principal, and
// the Principal is passed to every tool call so tools stay scoped to
// that owner. Fail closed: no principal, no protocol, not even for
// initialize.
package mcp

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"sort"
	"strconv"
	"strings"
	"sync"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/store"
)

// ProtocolVersion is the MCP revision this server speaks.
const ProtocolVersion = "2025-03-26"

// supportedProtocolVersions is every MCP revision this server
// can negotiate (API contracts lane item 35, Critic 5,
// 2026-12-07). Negotiation is real: when the client asks for a
// version in this list the server answers with it; for any
// other request (older, newer, or bogus) the server answers
// with its own ProtocolVersion, exactly as the MCP lifecycle
// specifies, and the client decides whether to continue. The
// old handler echoed whatever the client sent, so a bogus
// version was silently "agreed" and the session then ran on a
// protocol neither side had actually implemented.
var supportedProtocolVersions = []string{ProtocolVersion}

// negotiateProtocolVersion resolves the client's requested
// version against the supported list.
func negotiateProtocolVersion(requested string) string {
	for _, v := range supportedProtocolVersions {
		if requested == v {
			return v
		}
	}
	return ProtocolVersion
}

// ServerName and ServerVersion are reported in the initialize result.
// ServerVersion is the release version in real semantic versioning
// (SemVer). ServerBuild is the running build count, reported in the
// initialize result's _meta block, since serverInfo carries only
// name and version.
const (
	ServerName    = "cortex-critic-workbench"
	ServerVersion = "1.49.1"
	ServerBuild   = 78
)

// MaxBodyBytes caps one JSON-RPC request body.
const MaxBodyBytes = 4 << 20

// JSON-RPC 2.0 error codes used by this module.
const (
	CodeParseError     = -32700
	CodeInvalidRequest = -32600
	CodeMethodNotFound = -32601
	CodeInvalidParams  = -32602
	CodeUnauthorized   = -32001
	// CodeUnknownTool is distinct from CodeInvalidParams
	// (API contracts lane item 42, Critic 5, 2026-12-07):
	// an unknown tool name used to share the invalid-params
	// code, so a client could not tell a typo'd tool from a
	// malformed call. It sits in the JSON-RPC server-error
	// range (-32099 to -32000).
	CodeUnknownTool = -32004
)

// Principal is the authenticated identity a tool call runs as. It is
// defined here, not imported from the auth module, so the MCP seam
// stays decoupled: the wiring layer adapts its own user records to
// this shape inside its Authenticator implementation.
type Principal struct {
	UserID string
	Owner  string
	Email  string
	Role   string
}

// Authenticator authenticates one HTTP request. Returning an error
// rejects the request with HTTP 401 before any protocol handling.
type Authenticator interface {
	Authenticate(r *http.Request) (Principal, error)
}

// Tool is one MCP tool. Call receives the authenticated Principal and
// the raw arguments object, and returns either a string (used as the
// text content verbatim) or any JSON-marshalable value (marshaled to
// JSON text).
type Tool struct {
	Name        string
	Description string
	InputSchema json.RawMessage
	Call        func(ctx context.Context, p Principal, args json.RawMessage) (any, error)
}

// Errors returned by the registry.
var (
	ErrDuplicateTool = errors.New("mcp: tool already registered")
	ErrInvalidTool   = errors.New("mcp: tool needs a name and a Call func")
)

// Registry holds the tools the server exposes. Safe for concurrent
// use; registration normally happens once at startup.
type Registry struct {
	mu    sync.RWMutex
	tools map[string]Tool
}

// NewRegistry returns an empty registry.
func NewRegistry() *Registry {
	return &Registry{tools: make(map[string]Tool)}
}

// Register adds a tool. A duplicate name, an empty name, or a nil
// Call func is refused.
func (r *Registry) Register(t Tool) error {
	if strings.TrimSpace(t.Name) == "" || t.Call == nil {
		return ErrInvalidTool
	}
	r.mu.Lock()
	defer r.mu.Unlock()
	if _, exists := r.tools[t.Name]; exists {
		return fmt.Errorf("%w: %s", ErrDuplicateTool, t.Name)
	}
	r.tools[t.Name] = t
	return nil
}

// Tools returns the registered tools sorted by name.
func (r *Registry) Tools() []Tool {
	r.mu.RLock()
	defer r.mu.RUnlock()
	out := make([]Tool, 0, len(r.tools))
	for _, t := range r.tools {
		out = append(out, t)
	}
	sort.Slice(out, func(i, j int) bool { return out[i].Name < out[j].Name })
	return out
}

func (r *Registry) lookup(name string) (Tool, bool) {
	r.mu.RLock()
	defer r.mu.RUnlock()
	t, ok := r.tools[name]
	return t, ok
}

// rpcRequest is the JSON-RPC 2.0 envelope. ID stays raw so responses
// can carry it back verbatim and notifications (absent or null) can
// be told apart from a request with id 0 or "".
type rpcRequest struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      json.RawMessage `json:"id"`
	Method  string          `json:"method"`
	Params  json.RawMessage `json:"params"`
}

func (req *rpcRequest) isNotification() bool {
	return len(req.ID) == 0 || string(req.ID) == "null"
}

type rpcError struct {
	Code    int    `json:"code"`
	Message string `json:"message"`
}

type rpcResponse struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      json.RawMessage `json:"id"`
	Result  json.RawMessage `json:"result,omitempty"`
	Error   *rpcError       `json:"error,omitempty"`
}

type handler struct {
	reg  *Registry
	auth Authenticator
	log  *diag.Logger
}

// HandlerOption adjusts the handler built by NewHandler.
type HandlerOption func(*handler)

// WithErrorLog routes protocol refusals to the diag channel with
// the real error attached for operators. Client-facing error
// messages stay generic either way (audit 2026-10-29, finding
// 15); the logger only decides whether the server-side record
// exists inside this module. The wiring layer's Authenticator
// already logs auth failures of its own.
func WithErrorLog(l *diag.Logger) HandlerOption {
	return func(h *handler) { h.log = l }
}

// NewHandler returns the MCP HTTP handler. POST only. Authentication
// runs first on every request, including initialize and malformed
// bodies; failures are HTTP 401 with a JSON-RPC error body.
func NewHandler(reg *Registry, a Authenticator, opts ...HandlerOption) http.Handler {
	h := &handler{reg: reg, auth: a}
	for _, opt := range opts {
		opt(h)
	}
	return h
}

// logRefusal records a protocol refusal in the diag channel with
// the real error attached. The error text never crosses the wire:
// auth errors in particular would otherwise oracle account state
// (unknown user vs bad password vs unapproved) to anyone probing
// candidate credentials.
func (h *handler) logRefusal(event, message string, err error) {
	if h.log == nil {
		return
	}
	h.log.Refuse("mcp", event, message, "error", err.Error())
}

func (h *handler) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodPost {
		w.Header().Set("Allow", http.MethodPost)
		http.Error(w, "mcp: POST only", http.StatusMethodNotAllowed)
		return
	}
	principal, err := h.auth.Authenticate(r)
	if err != nil {
		h.logRefusal("auth_refused", "mcp authentication refused", err)
		h.writeError(w, http.StatusUnauthorized, nil, CodeUnauthorized, "unauthorized")
		return
	}
	body, err := io.ReadAll(io.LimitReader(r.Body, MaxBodyBytes))
	if err != nil {
		h.logRefusal("body_read_failed", "mcp request body could not be read", err)
		h.writeError(w, http.StatusOK, nil, CodeParseError, "read error")
		return
	}
	var req rpcRequest
	if err := json.Unmarshal(body, &req); err != nil {
		h.logRefusal("parse_failed", "mcp request body is not valid JSON-RPC", err)
		h.writeError(w, http.StatusOK, nil, CodeParseError, "parse error")
		return
	}
	if req.isNotification() {
		// Notifications are never answered. notifications/initialized
		// and every other notifications/* method are accepted silently.
		w.WriteHeader(http.StatusAccepted)
		return
	}
	switch req.Method {
	case "initialize":
		h.handleInitialize(w, &req)
	case "ping":
		h.writeResult(w, req.ID, json.RawMessage(`{}`))
	case "tools/list":
		h.handleToolsList(w, &req)
	case "tools/call":
		h.handleToolsCall(r.Context(), w, &req, principal)
	default:
		h.writeError(w, http.StatusOK, req.ID, CodeMethodNotFound, "method not found")
	}
}

func (h *handler) handleInitialize(w http.ResponseWriter, req *rpcRequest) {
	requested := ""
	if len(req.Params) > 0 {
		var params struct {
			ProtocolVersion string `json:"protocolVersion"`
		}
		if err := json.Unmarshal(req.Params, &params); err == nil {
			requested = params.ProtocolVersion
		}
	}
	version := negotiateProtocolVersion(requested)
	if requested != "" && requested != version && h.log != nil {
		h.log.Info("mcp", "protocol_version_negotiated", "client asked for an MCP version this server does not speak; answered with the server version", "requested", requested, "answered", version)
	}
	result := map[string]any{
		"protocolVersion": version,
		"capabilities":    map[string]any{"tools": map[string]any{}},
		"serverInfo":      map[string]any{"name": ServerName, "version": ServerVersion},
		"_meta":           map[string]any{"build": ServerBuild},
	}
	raw, _ := json.Marshal(result)
	h.writeResult(w, req.ID, raw)
}

// toolsListPageSize is the tools/list page size (API
// contracts lane item 41, Critic 5, 2026-12-07): the door
// used to ignore the cursor parameter entirely, so a client
// paging the tool list silently got page one forever. The
// cursor is the decimal offset of the next page, an opaque
// string to clients; a cursor that does not parse or points
// past the end is refused as invalid params, never ignored.
const toolsListPageSize = 10

func (h *handler) handleToolsList(w http.ResponseWriter, req *rpcRequest) {
	tools := h.reg.Tools()
	offset := 0
	if len(req.Params) > 0 {
		var params struct {
			Cursor string `json:"cursor"`
		}
		if err := json.Unmarshal(req.Params, &params); err != nil {
			h.logRefusal("invalid_params", "mcp tools/list params are not valid JSON", err)
			h.writeError(w, http.StatusOK, req.ID, CodeInvalidParams, "invalid params")
			return
		}
		if params.Cursor != "" {
			n, err := strconv.Atoi(params.Cursor)
			if err != nil || n < 0 || n > len(tools) {
				h.logRefusal("invalid_cursor", "mcp tools/list cursor does not name a page", errors.New("tools/list cursor out of range"))
				h.writeError(w, http.StatusOK, req.ID, CodeInvalidParams, "invalid cursor")
				return
			}
			offset = n
		}
	}
	end := offset + toolsListPageSize
	if end > len(tools) {
		end = len(tools)
	}
	list := make([]map[string]any, 0, end-offset)
	for _, t := range tools[offset:end] {
		schema := t.InputSchema
		if len(schema) == 0 {
			schema = json.RawMessage(`{"type":"object"}`)
		}
		list = append(list, map[string]any{
			"name":        t.Name,
			"description": t.Description,
			"inputSchema": schema,
		})
	}
	result := map[string]any{"tools": list}
	if end < len(tools) {
		result["nextCursor"] = strconv.Itoa(end)
	}
	raw, _ := json.Marshal(result)
	h.writeResult(w, req.ID, raw)
}

func (h *handler) handleToolsCall(ctx context.Context, w http.ResponseWriter, req *rpcRequest, p Principal) {
	var params struct {
		Name      string          `json:"name"`
		Arguments json.RawMessage `json:"arguments"`
	}
	if len(req.Params) > 0 {
		if err := json.Unmarshal(req.Params, &params); err != nil {
			h.logRefusal("invalid_params", "mcp tools/call params are not valid JSON", err)
			h.writeError(w, http.StatusOK, req.ID, CodeInvalidParams, "invalid params")
			return
		}
	}
	tool, ok := h.reg.lookup(params.Name)
	if !ok {
		h.logRefusal("unknown_tool", "mcp tools/call named a tool that is not registered", errors.New("unknown tool: "+params.Name))
		h.writeError(w, http.StatusOK, req.ID, CodeUnknownTool, "unknown tool")
		return
	}
	args := params.Arguments
	if len(args) == 0 {
		args = json.RawMessage(`{}`)
	}
	value, err := tool.Call(ctx, p, args)
	if err != nil {
		// Tool error hygiene (item 42): the real error is
		// logged server-side, always. The client sees the
		// message only when the tool authored it for clients,
		// which this codebase marks by prefixing the message
		// with the tool's own name; a raw error from a
		// dependency (a store, a client) is masked to a safe
		// category so internals never ride the wire the way
		// they used to.
		h.logRefusal("tool_failed", "mcp tool call failed", err)
		raw, _ := json.Marshal(map[string]any{
			"content": []map[string]any{{"type": "text", "text": clientSafeToolError(params.Name, err)}},
			"isError": true,
		})
		h.writeResult(w, req.ID, raw)
		return
	}
	var text string
	if s, isString := value.(string); isString {
		text = s
	} else {
		raw, mErr := json.Marshal(value)
		if mErr != nil {
			h.logRefusal("result_marshal_failed", "mcp tool result could not be marshaled", mErr)
			raw, _ := json.Marshal(map[string]any{
				"content": []map[string]any{{"type": "text", "text": "tool result not marshalable"}},
				"isError": true,
			})
			h.writeResult(w, req.ID, raw)
			return
		}
		text = string(raw)
	}
	raw, _ := json.Marshal(map[string]any{
		"content": []map[string]any{{"type": "text", "text": text}},
		"isError": false,
	})
	h.writeResult(w, req.ID, raw)
}

// clientSafeToolError maps a tool failure to the message a
// client may see (API contracts lane item 42, Critic 5,
// 2026-12-07). An error the tool authored for its caller
// carries the tool's own name as a prefix and passes through
// unchanged: those messages are the tools' documented client
// contract. Anything else came from a dependency and is
// masked: a store not-found becomes a plain not-found naming
// the tool, and every other failure becomes one safe sentence
// pointing at the server log, where the real error was just
// written.
func clientSafeToolError(tool string, err error) string {
	if strings.HasPrefix(err.Error(), tool+": ") {
		return err.Error()
	}
	if errors.Is(err, store.ErrNotFound) {
		return tool + ": not found"
	}
	return tool + ": the tool failed inside the server; the failure is in the server log"
}

func (h *handler) writeResult(w http.ResponseWriter, id json.RawMessage, result json.RawMessage) {
	h.write(w, http.StatusOK, rpcResponse{JSONRPC: "2.0", ID: idOrNull(id), Result: result})
}

func (h *handler) writeError(w http.ResponseWriter, status int, id json.RawMessage, code int, message string) {
	h.write(w, status, rpcResponse{JSONRPC: "2.0", ID: idOrNull(id), Error: &rpcError{Code: code, Message: message}})
}

func (h *handler) write(w http.ResponseWriter, status int, resp rpcResponse) {
	raw, err := json.Marshal(resp)
	if err != nil {
		http.Error(w, "mcp: encode error", http.StatusInternalServerError)
		return
	}
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	_, _ = w.Write(raw)
}

func idOrNull(id json.RawMessage) json.RawMessage {
	if len(id) == 0 {
		return json.RawMessage("null")
	}
	return id
}
