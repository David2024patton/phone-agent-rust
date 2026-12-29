# internal/acctdoors

Account HTTP doors: signup, login, sessions, API keys, profiles, and the admin account surface. Each handler is a method on the family Service, which reaches the rest of the system only through its Host interface.

## Public surface

Types: `ActivityEntry`, `Host`, `PersonEntry`, `Profile`, `ProfileRecord`, `ProfileService`, `Service`, `WebsiteEntry`.

Functions and methods: `ActivityFor`, `AllProfiles`, `AssignAndSaveProfile`, `AttachUserDataPersistence`, `AvatarPartID`, `BuildPeople`, `CheckWebsiteLimit`, `CodeMailer`, `CountWebsites`, `EnsureProfile`, `GetProfile`, `HandleAdminCreateKey`, `HandleAdminCreateUser`, `HandleAuthLink`, `HandleCreateKey`, `HandleGetMe`, `HandleGetMyAvatar`, `HandleGetPersonAvatar`, `HandleListKeys`, `HandleLogin`, `HandleLoginCode`, `HandleLogout`, `HandlePatchMe`, `HandlePeople`, `HandleRevokeKey`, `HandleSetupGet`, `HandleSetupPost`, `HandleSetupStatus`, `HandleSignup`, `HandleSignupCode`, `HandleUploadAvatar`, `IssueAndSendCode`, `LoadAvatar`, `LogActivity`, `MePayload`, `MemberOwnerFor`, `New`, `NewGrantChecker`, `NewProfileService`, `PasswordLoginAllowed`, `PersisterRef`, `PersonColor`, `PersonEntryFor`, `PersonInitials`, `ProfileForRead`, `Profiles`, `Reset`, `ResetCodeLimitersForTest`, `ResetProfileServiceForTest`, `ResetSignupLimiterForTest`, `RunGrantProbe`, `SaveAvatar`, `SaveProfile`, `SetCodeLimitersForTest`, `SetWebsiteUsage`, `SiteRoleFor`, `TrackWebsiteUse`, `UserWebsiteLimit`, `Website`, `WebsitesFor`.

Constants and variables: `ActivityAvatarSet`, `ActivityGateVerdict`, `ActivityLogin`, `ActivityRunCreated`, `ActivitySecretSet`, `ActivitySignup`, `ActivityUploadCreated`, `ActivityWebsiteAdded`, `AvatarChunkChars`, `CandyPalette`, `DashboardActivityCap`, `DefaultMemberWebsiteLimit`, `PeopleProfileSource`, `PeopleUserSource`, `SiteRoleMember`, `SiteRoleOwner`, `TableAvatarMeta`, `TableAvatarPart`, `TableProfile`, `UserData`, `WebsiteLimitMessage`.

## Neighbors

Imports: `internal/auth`, `internal/config`, `internal/diag`, `internal/grants`, `internal/idgen`, `internal/limit`, `internal/mailer`, `internal/persist`, `internal/surrealdb`, `internal/tagging`, `internal/webapi`.
