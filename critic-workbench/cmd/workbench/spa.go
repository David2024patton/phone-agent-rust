package main

import (
	"net/http"
	"os"
	"path"
	"path/filepath"
	"strings"
)

// bootFiles are the Flutter web boot chain: the page, its bootstrap,
// the service worker script, and the compiled app. They are served
// no-cache so a browser refresh or a pull-to-refresh always
// revalidates them and a fresh deploy shows up on the next load
// instead of whenever a cached copy happens to expire. Hashed
// assets below the boot chain keep the file server's defaults.
var bootFiles = map[string]bool{
	"/index.html":                true,
	"/flutter_bootstrap.js":      true,
	"/flutter_service_worker.js": true,
	"/flutter.js":                true,
	"/main.dart.js":              true,
	"/version.json":              true,
}

// spaHandler serves a Flutter web build directory as a single page
// app: real files are served as files, page routes (no file
// extension) fall back to index.html so client-side navigation
// survives a refresh, and missing asset-like paths 404 honestly
// instead of returning HTML where JS was expected. The pattern is
// the one proven on iTaK Learn after http.FileServer served a
// directory listing in production.
func spaHandler(dir string) http.Handler {
	fs := http.FileServer(http.Dir(dir))
	index := filepath.Join(dir, "index.html")
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		clean := path.Clean("/" + r.URL.Path)
		full := filepath.Join(dir, filepath.FromSlash(clean))
		if info, err := os.Stat(full); err == nil && !info.IsDir() {
			if bootFiles[clean] {
				w.Header().Set("Cache-Control", "no-cache")
			}
			fs.ServeHTTP(w, r)
			return
		}
		if strings.Contains(path.Base(clean), ".") {
			http.NotFound(w, r)
			return
		}
		w.Header().Set("Cache-Control", "no-cache")
		http.ServeFile(w, r, index)
	})
}
