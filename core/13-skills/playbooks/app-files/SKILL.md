---
name: app-files
description: Guides work inside the Files app: finding files in Recents, Downloads, Documents, Images, and device storage, searching by name, previewing files, and moving, renaming, or sharing one file at a time. Use when the user asks where a file is, or wants a file opened, moved, renamed, or shared.
when: The owner asks where a file is, wants one opened, moved, renamed, or shared
apps: com.google.android.documentsui
tools: current_app, screen_summary, screen_capture, tap, long_press, scroll, type_text, launch_app, system_button
keywords: files, download, documents, folder, storage
metadata:
  requires:
    bins: []
    env: []
---
Open with `launch_app` on com.google.android.documentsui, then read `screen_summary`.
The home screen lists places on the side: Recents, Downloads, Documents, Images, and the device storage.
Downloads is where saved attachments and browser files land; Recents is fastest when the file just arrived.
Use the search field with `type_text` when the owner knows part of the file name.
Tap a file once to preview it; `long_press` selects it and opens the move, rename, and share actions.
Read the file name, size, and date in the summary before acting, so the right file is the one touched.
Move or rename one file at a time, then verify it shows in the new place or under the new name.
Check `current_app` after opening a file, since previews hand off to other apps.
Never delete a file without the owner naming that exact file and saying to delete it.
Never empty the trash or a whole folder on a general tidy up request.
If two files share a name, stop and ask which one; do not guess.
