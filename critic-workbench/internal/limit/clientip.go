package limit

import (
	"net"
	"net/http"
	"strings"
)

// LoginClientIP keys a request for the limiter: the LAST
// X-Forwarded-For entry when the ingress supplied one (the entry
// Traefik appended, naming the peer it actually saw), else the
// host part of the remote address.
func LoginClientIP(r *http.Request) string {
	if xff := strings.TrimSpace(r.Header.Get("X-Forwarded-For")); xff != "" {
		parts := strings.Split(xff, ",")
		for i := len(parts) - 1; i >= 0; i-- {
			if ip := strings.TrimSpace(parts[i]); ip != "" {
				return ip
			}
		}
	}
	host, _, err := net.SplitHostPort(r.RemoteAddr)
	if err != nil {
		return r.RemoteAddr
	}
	return host
}
