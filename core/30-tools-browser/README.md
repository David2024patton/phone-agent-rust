# 30-tools-browser

The browser tools family (parity item KG20): fifteen tools
over an offscreen WebView host, shaped after the original's
browser family (MAPPING-LEDGER Part 3, Browser).

The crate is transport free. It owns the tool contract (the
fifteen names, classes, descriptions, and schemas), the page
state shape and its plain rendering for the model, the pure
decision logic (history steps, load settling, target and URL
rules), and one runner module per tool. The shell owns the
WebView itself behind the `BrowserHost` seam in `host.rs`:
the Java `BrowserController` in the app shell implements the
host operations over a WebView that lives in an offscreen
virtual display window, so the page renders and reports
itself visible while nobody watches it.

The honesty law (0.36.63) binds the whole family: a
navigation or action claim follows a real check of the page
state, never the intent. The host waits for the document an
action triggered to commit and finish, reads state from the
committed document, and fails in plain words when no page
came (a download, a refused scheme, a navigation that never
started) instead of reporting the previous page.

Every runner outcome carries one notice line with an event
name and a status word only, never page content or typed
text, for the shell's diag log and Beacon pulse.
