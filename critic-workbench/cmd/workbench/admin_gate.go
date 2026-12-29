package main

// The admin gate (modularity lane, Lane 8, Critic 8): every
// module's Host asks the app for this gate, so it lives with
// the wiring shell, over the app's own authentication.

import (
	"net/http"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/webapi"
)

// requireAdminHandler wraps a handler so only authenticated
// admin accounts reach it, the same gate as the /api/admin/*
// routes (session token or ccw_ API key, plus the admin
// role). It exists for /debug (audit 2026-10-29, finding
// 12): the debug payload is server diagnostics, so it is not
// public surface. Unauthenticated requests get 401 and
// authenticated non-admins get 403, both answered by
// requireAdmin before the wrapped handler runs.
func (a *app) requireAdminHandler(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if _, ok := a.requireAdmin(w, r); !ok {
			return
		}
		next.ServeHTTP(w, r)
	})
}

// requireAdmin resolves the request's account and reports
// whether it carries the admin role, answering the refusal
// itself when it does not.
func (a *app) requireAdmin(w http.ResponseWriter, r *http.Request) (auth.User, bool) {
	user, err := a.authenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return auth.User{}, false
	}
	if user.Role != auth.RoleAdmin {
		a.log.Refuse("admin", "admin_required", "non-admin attempted an admin route", "user_id", user.ID)
		webapi.WriteAPIError(w, http.StatusForbidden, "", "admin required")
		return auth.User{}, false
	}
	return user, true
}
