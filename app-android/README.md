# app-android (Kotlin shim)

The thin Android shell. Its whole job is to host the Rust core and
expose the platform powers Android only gives to Kotlin:

- AccessibilityService: node tree reads, gestures, screenshots
- Shizuku bridge for the virtual display (module 11 owns the policy)
- Overlays and the floating capsule
- Microphone capture and speaker output
- Notifications, foreground service, permissions, intents
- The settings screens, rendering state owned by Rust

No decisions live here. If a choice matters, it is made in Rust and
the shim carries it out. Phase 0: this folder is a placeholder; the
Gradle scaffold lands with the first working build.
