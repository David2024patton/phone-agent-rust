# internal/auth

Provides gated, role based access for the Critic Workbench.

Phase 0 scope: in-memory store only. Persistence arrives behind the
same Store type in a later phase. Every check fails closed: unknown,
expired, unapproved, or malformed input is refused, never defaulted in.

Password hashing is PBKDF2-HMAC-SHA256 from the standard library only
(crypto/hmac, crypto/sha256, crypto/rand, crypto/subtle). No external
dependency is required, so go.mod stays untouched.

## Public surface

Types: `APIKey`, `Owner`, `Persister`, `Role`, `Session`, `Store`, `User`.

Functions and methods: `APIKeyCap`, `Authenticate`, `AuthenticateAPIKey`, `ChangePassword`, `CheckPassword`, `ConsumeLink`, `CreateAPIKey`, `CreateSession`, `CreateUser`, `CreateUserProvisioned`, `GetUser`, `GetUserByEmail`, `HasLiveCode`, `HashPassword`, `IsAdmin`, `IssueCode`, `IssueLinkCode`, `ListAPIKeys`, `NewStore`, `RequireAdmin`, `RequireAdminSession`, `ReservedOwner`, `RevokeAPIKey`, `RevokeSession`, `SetAPIKeyCap`, `SetApproved`, `SetPersister`, `SweepExpired`, `UserByOwner`, `UserCount`, `Valid`, `ValidateSession`, `VerifyCode`.

Constants and variables: `CodeDigits`, `CodePurposeLogin`, `CodePurposeSetup`, `CodePurposeSignup`, `CodePurposeTest`, `CodeTTL`, `DefaultMaxLiveAPIKeysPerUser`, `ErrAPIKeyCapExceeded`, `ErrAPIKeyNotFound`, `ErrBadCredentials`, `ErrDuplicateEmail`, `ErrForbidden`, `ErrInvalidAPIKey`, `ErrInvalidCode`, `ErrInvalidEmail`, `ErrInvalidOwner`, `ErrInvalidRole`, `ErrNotApproved`, `ErrOwnerReserved`, `ErrSessionExpired`, `ErrSessionNotFound`, `ErrShortPassword`, `ErrUserNotFound`, `KeyPrefix`, `MaxCodeAttempts`, `MinPasswordLen`, `OwnerChris`, `OwnerDavid`, `OwnerShared`, `RoleAdmin`, `RoleUser`.

## Neighbors

Imports: `internal/diag`.
