package pagination

// Cursor pagination for the list doors (API contracts lane
// item 41, Critic 5, 2026-12-07). GET /api/runs and
// GET /api/uploads used to return the caller's whole history
// in one response, which grows without bound. Both doors now
// accept limit and cursor query parameters and answer with a
// next_cursor field beside the list:
//
//   - no parameters: the full list, exactly as before, with
//     next_cursor empty;
//   - limit=N: at most N items; next_cursor names where the
//     next page starts when more remain, and is empty on the
//     last page;
//   - cursor=<id>: the page starts right after the item with
//     that id (keyset pagination: the lists are newest-first
//     and new items prepend, so an id cursor stays stable
//     while pages are walked). A cursor naming no item of the
//     caller's is a 400, never silently ignored.
//
// A cursor with no limit pages at defaultListPageSize.

import (
	"errors"
	"net/http"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/webapi"
	"strconv"
	"strings"
)

const DefaultListPageSize = 100
const MaxListPageSize = 500

// listPage is one parsed page request.
type ListPage struct {
	Limit  int
	Cursor string
}

// parseListPage reads limit and cursor off the query. ok is
// false when it already wrote the refusal.
func ParseListPage(log *diag.Logger, w http.ResponseWriter, r *http.Request) (ListPage, bool) {
	q := r.URL.Query()
	p := ListPage{Cursor: strings.TrimSpace(q.Get("cursor"))}
	if raw := strings.TrimSpace(q.Get("limit")); raw != "" {
		n, err := strconv.Atoi(raw)
		if err != nil || n < 1 || n > MaxListPageSize {
			log.Refuse("api", "list_bad_page", "list refused: limit is not a usable page size", "limit", raw)
			webapi.WriteAPIError(w, http.StatusBadRequest, "", "limit must be a whole number between 1 and 500")
			return p, false
		}
		p.Limit = n
	}
	if p.Limit == 0 && p.Cursor != "" {
		p.Limit = DefaultListPageSize
	}
	return p, true
}

// applyListPage cuts one page out of a newest-first list. ids
// returns the id of the item at an index. It returns the page
// and the next cursor ("" when the page reaches the end). A
// cursor that names no item is an error, so a stale or foreign
// cursor is refused by name instead of silently restarting
// the list.
func ApplyListPage[T any](items []T, idOf func(T) string, p ListPage) ([]T, string, error) {
	start := 0
	if p.Cursor != "" {
		found := false
		for i, it := range items {
			if idOf(it) == p.Cursor {
				start = i + 1
				found = true
				break
			}
		}
		if !found {
			return nil, "", ErrUnknownCursor
		}
	}
	rest := items[start:]
	if p.Limit == 0 || len(rest) <= p.Limit {
		return rest, "", nil
	}
	page := rest[:p.Limit]
	return page, idOf(page[len(page)-1]), nil
}

var ErrUnknownCursor = errors.New("cursor does not name an item in this list")
