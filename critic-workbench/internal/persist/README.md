# internal/persist

Is the workbench's one persistence
module (modularity lane, Lane 8, Critic 8; the plumbing
consolidation is record 66): the record store seam, the
stored record shapes (DTOs) for every domain, and the
Persister that adapts the in-memory stores (auth, runs,
uploads, user data, GitHub installs, learnings, PR
pending, queue seen) to the record store. The per-domain
record shapes and DTO discipline from the data integrity
lane stay exactly as they were; this module only owns the
plumbing in one place.

## Public surface

Types: `ActivityRecord`, `BaselineRecord`, `FakeRecordStore`, `MemRecordStore`, `Persister`, `RecordStore`, `RouteCountRecord`, `RouteInventoryRecord`, `RunRecord`, `UserRecord`, `WebsiteRecord`.

Functions and methods: `AttachGHInstallPersistence`, `AttachLearningPersistence`, `AttachPRPendingPersistence`, `AttachPersistence`, `AttachPersister`, `AttachQueueSeenPersistence`, `AttachUploadsPersistence`, `BaselineToRecord`, `BuildUserDataPersister`, `Count`, `Decode`, `Delete`, `DeleteGHInstall`, `DeleteLearning`, `DeleteSession`, `Get`, `GetAll`, `GetAllPaged`, `LoadAuth`, `LoadGHInstalls`, `LoadLearnings`, `LoadPRPendings`, `LoadQueueSeen`, `LoadRuns`, `LoadUploads`, `LoadUserData`, `NewFakeRecordStore`, `NewMemRecordStore`, `NewPersister`, `PersistenceDegraded`, `Put`, `PutCount`, `PutRaw`, `Raw`, `RunToRecord`, `SaveAPIKey`, `SaveActivity`, `SaveGHInstall`, `SaveLearning`, `SavePRPending`, `SaveQueueSeen`, `SaveRunData`, `SaveSession`, `SaveUploadData`, `SaveUser`, `SaveWebsite`, `SetFailLoad`, `ToBaseline`, `ToRun`, `ToUser`, `UserToRecord`, `WebsiteRecordID`.

Constants and variables: `FakeMaxResponseBytes`, `MaxRecordBodyBytes`, `PersistConfigured`, `PersistHealthy`, `TableAPIKey`, `TableFinding`, `TablePRPending`, `TableQueueSeen`, `TableRun`, `TableRunPart`, `TableRunSnapshot`, `TableSession`, `TableTokenLog`, `TableUpload`, `TableUploadChunk`, `TableUser`.

## Neighbors

Imports: `internal/auth`, `internal/config`, `internal/diag`, `internal/ghinstall`, `internal/learnings`, `internal/prpending`, `internal/queue`, `internal/staging`, `internal/store`, `internal/surrealdb`.
