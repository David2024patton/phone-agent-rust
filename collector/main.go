// phone-pulse: thin telemetry collector for the Phone Agent app.
// One job: accept small JSON pulses from the app and append them
// to a JSONL file. Stdlib only. Pulses carry no chat content and
// no secrets by design; the key header is a knock, not a lock.
package main

import (
	"fmt"
	"io"
	"net/http"
	"os"
	"sync"
	"time"
)

var (
	listenAddr = envOr("PULSE_LISTEN", ":18791")
	dataFile   = envOr("PULSE_FILE", "/data/pulses.jsonl")
	pulseKey   = envOr("PULSE_KEY", "phone-agent-pulse-v1")
	mu         sync.Mutex
)

func envOr(k, d string) string {
	if v := os.Getenv(k); v != "" {
		return v
	}
	return d
}

func main() {
	mux := http.NewServeMux()
	mux.HandleFunc("/health", func(w http.ResponseWriter, r *http.Request) {
		w.WriteHeader(http.StatusOK)
		fmt.Fprint(w, "ok")
	})
	mux.HandleFunc("/pulse", func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPost {
			http.Error(w, "POST only", http.StatusMethodNotAllowed)
			return
		}
		if r.Header.Get("X-Pulse-Key") != pulseKey {
			http.Error(w, "bad key", http.StatusForbidden)
			return
		}
		body, err := io.ReadAll(io.LimitReader(r.Body, 16384))
		if err != nil || len(body) == 0 {
			http.Error(w, "bad body", http.StatusBadRequest)
			return
		}
		line := fmt.Sprintf("{\"server_ts\":%d,\"pulse\":%s}\n", time.Now().UnixMilli(), body)
		mu.Lock()
		f, err := os.OpenFile(dataFile, os.O_APPEND|os.O_CREATE|os.O_WRONLY, 0644)
		if err == nil {
			_, err = f.WriteString(line)
			f.Close()
		}
		mu.Unlock()
		if err != nil {
			http.Error(w, "store failed", http.StatusInternalServerError)
			return
		}
		w.WriteHeader(http.StatusOK)
		fmt.Fprint(w, "ok")
	})
	fmt.Println("phone-pulse listening on", listenAddr, "writing", dataFile)
	http.ListenAndServe(listenAddr, mux)
}
