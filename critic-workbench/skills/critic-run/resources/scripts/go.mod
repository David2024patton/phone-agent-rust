// Fences the skill's reference mirror of the method scripts out of the
// app module. The mirror is a partial reading copy for the hosting
// Muse, not a build target of this repo; without this file the root
// module's ./... walks it and its go:embed of the app bundle fails.
module criticworkbench

go 1.25.0
