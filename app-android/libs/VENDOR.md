# Vendored libraries

## Shizuku

- Artifacts: dev.rikka.shizuku:api:13.1.5 and dev.rikka.shizuku:provider:13.1.5, plus the api artifact's own compile-scope dependencies dev.rikka.shizuku:aidl:13.1.5 and dev.rikka.shizuku:shared:13.1.5 (the api classes extend the aidl stub classes, so the dex step needs them on the input list; without them d8 warns that moe.shizuku.server stub types are missing).
- Source: Maven Central
  - https://repo1.maven.org/maven2/dev/rikka/shizuku/api/13.1.5/api-13.1.5.aar
  - https://repo1.maven.org/maven2/dev/rikka/shizuku/provider/13.1.5/provider-13.1.5.aar
  - https://repo1.maven.org/maven2/dev/rikka/shizuku/aidl/13.1.5/aidl-13.1.5.aar
  - https://repo1.maven.org/maven2/dev/rikka/shizuku/shared/13.1.5/shared-13.1.5.aar
- Fetched: 2026-12-21
- Files: each AAR is a zip; the classes.jar inside it is stored here.
  - shizuku-api.jar: 25678 bytes, sha256 4315fcd853f487321548be5a997749fe43105fa29aaaa6f6e7a8cdc958a38357
  - shizuku-provider.jar: 6671 bytes, sha256 35aee86b938cb8d06b315c9d73c30f41ec7cfdc10009a5de83733bc5c4db5051
  - shizuku-aidl.jar: 25083 bytes, sha256 584945c98f21b0c4e3ccdb74b51528f89852174c30bb2a4786c43a8ca456e496
  - shizuku-shared.jar: 2130 bytes, sha256 8557b8c715d374f8da18e148ca5b971d1c7435e91447e6d4f7664403c7328760
- Why: the Shizuku transport for the Phase 8 virtual display.
