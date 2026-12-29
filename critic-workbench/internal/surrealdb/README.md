# internal/surrealdb

Is the workbench's client for its own
SurrealDB database: the store that holds workbench accounts,
API keys, sessions, and critique runs, so they survive process
restarts (TODO T-1.4, PLAN S3).

It speaks the SurrealDB v2 /key REST contract only:

PUT    {base}/key/{table}/{id}   create or replace one record
GET    {base}/key/{table}        list every record in a table
DELETE {base}/key/{table}/{id}   delete one record

Every request carries the Surreal-NS and Surreal-DB headers and
HTTP Basic auth, and every response uses the v2 envelope shape
[{"result": ..., "status": "OK", "time": "..."}]. A call only
succeeds when the HTTP status is 2xx and the envelope status is
"OK". Record level reads filter client side; the tables here are
tiny by design (two owners, their keys, their runs), so no
SurrealQL is built anywhere in this package.

This database is not Cortex. The Cortex knowledge brain lives at
cortex.alphaflux.net behind its own query API and is reached through
internal/cortexclient; this package never talks to it. The
workbench database is the app's private bookkeeping store, and
the Cortex client is the knowledge seam. Keeping the two apart
means a workbench restart or schema change can never touch the
shared brain.

Credentials and record contents are never written to errors or
logs: failures name only the operation, the table, the HTTP
status, and a short snippet of the response body.

## Public surface

Types: `Client`.

Functions and methods: `Delete`, `Get`, `GetAll`, `GetAllPaged`, `New`, `Put`.

## Neighbors

Imports: `internal/diag`.
