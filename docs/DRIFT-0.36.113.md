# DRIFT 0.36.113: rotation lock, every activity pinned to portrait

## What shipped

David's phone-test fix (2026-12-27 12:59 EST): the app
must not rotate. Every activity declared in
app-android/AndroidManifest.xml now carries
android:screenOrientation="portrait". Nothing else in
the manifest changed: the diff is 38 inserted lines,
one per activity, and no other file of behavior moved.

This is a defect fix, not a parity ledger item. No
PARITY-LEDGER row flips in this release.

## The defect it kills

Turning the phone sideways in the middle of a download
made the download box vanish. A rotation destroys and
recreates the visible activity, and the download
surface did not survive that recreation. With every
activity pinned to portrait there is no sideways turn,
so the recreation never happens and the download box
stays where it was put. The lock also settles the
general complaint behind the report: no screen in the
app turns sideways at all, on any phone, ever.

## Lock form chosen, and why

The form is android:screenOrientation="portrait".

- "portrait" pins the activity to the device natural
  portrait orientation and never flips.
- "sensorPortrait" was the other candidate. It allows
  both portrait and reverse portrait and picks between
  them from the sensor, so a phone held upside down
  still rotates 180 degrees. That is still rotation,
  and David's order is that the app must not rotate.
  The strict form wins.

## Activity inventory

One manifest is in this build's control:
app-android/AndroidManifest.xml. The build links that
single manifest directly with aapt2 (app-android/
build.sh); there is no manifest merging step and no
library manifest anywhere in the tree, so this list is
the whole shipped set. Before this release every one
of the 38 activities had NO screenOrientation value
(unset: the platform default, free rotation). After
this release every one carries "portrait".

| # | Activity | Before | After |
|---|----------|--------|-------|
| 1 | .CaptureConsentActivity | unset | portrait |
| 2 | .OnboardingActivity | unset | portrait |
| 3 | .OpeningActivity | unset | portrait |
| 4 | .HomeActivity | unset | portrait |
| 5 | .MainActivity | unset | portrait |
| 6 | .SettingsActivity | unset | portrait |
| 7 | .CustomSectionActivity | unset | portrait |
| 8 | .SignInListActivity | unset | portrait |
| 9 | .MemoryActivity | unset | portrait |
| 10 | .SkillsActivity | unset | portrait |
| 11 | .JobsActivity | unset | portrait |
| 12 | .VoiceActivity | unset | portrait |
| 13 | .ProvidersActivity | unset | portrait |
| 14 | .ModelsProvidersActivity | unset | portrait |
| 15 | .ToolsActivity | unset | portrait |
| 16 | .RouterActivity | unset | portrait |
| 17 | .GithubWorkspaceActivity | unset | portrait |
| 18 | .GithubActivity | unset | portrait |
| 19 | .GitlabActivity | unset | portrait |
| 20 | .ForgejoActivity | unset | portrait |
| 21 | .BitbucketActivity | unset | portrait |
| 22 | .AzureActivity | unset | portrait |
| 23 | .SourcehutActivity | unset | portrait |
| 24 | .OauthCallbackActivity | unset | portrait |
| 25 | .GuideActivity | unset | portrait |
| 26 | .SlotActivity | unset | portrait |
| 27 | .SavedActivity | unset | portrait |
| 28 | .DraftsActivity | unset | portrait |
| 29 | .PalsActivity | unset | portrait |
| 30 | .PalEditActivity | unset | portrait |
| 31 | .CrewsActivity | unset | portrait |
| 32 | .CrewEditActivity | unset | portrait |
| 33 | .CrewChatActivity | unset | portrait |
| 34 | .ApprovalsActivity | unset | portrait |
| 35 | .PerceptionActivity | unset | portrait |
| 36 | .CapsuleActivity | unset | portrait |
| 37 | .HandsActivity | unset | portrait |
| 38 | .WorkspaceConfigActivity | unset | portrait |

Count: 38 declared, 38 locked, 0 left unlocked.

## Future idea, recorded only, NOT built

The internal browser may one day rotate for
desktop-mode viewing.

That sentence is the whole of it. This release builds
nothing toward it: no code, no setting, no half-built
door. If it is ever built, it will be its own release
with its own decision from David.

## Proof

PENDING: filled in by the lane after the gate run, the
server build, and the emulator drive (or the
PHONE-PROOF steps if the emulator cannot be driven
under server load).
