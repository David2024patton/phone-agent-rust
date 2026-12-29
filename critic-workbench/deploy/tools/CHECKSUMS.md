# Critic Tools Image Checksums (`deploy-critic-tools:local`)

Recorded from `deploy-critic-tools:local` on `2026-11-29` (`verify-tools.sh`: `48 OK, 0 MISSING, 15 EXCLUDED`). The repomix line below was measured from the rebuilt image on 2026-12-09 (release 1.40.0, Lane B: repomix 1.19.0 pinned in the npm group; /usr/local/bin/repomix is the package's bin symlink and the hash is of its target file).

The T-I.18 / T-I.19 wave is included in this recording: the image
was rebuilt on the server with the Go Precheck Toolpack v2
binaries and the threat database sync script, and the sha256
lines for `/usr/local/bin/govulncheck`, `/usr/local/bin/nilaway`,
`/usr/local/bin/gosec`, `/usr/local/bin/deadcode`, and
`/usr/local/bin/sync-vuln-db` below were measured from that built
image. The four go install pins in the Dockerfile
(govulncheck v1.1.4, gosec v2.22.9, deadcode v0.38.0, nilaway
@latest resolved at build time) all installed as written. Note:
gosec built by `go install` reports its own version as `dev`;
that is the expected self-report for the go install route, and
the pinned module version is the record that counts.

```text
9f7dedb4e23f89f2922073d1a6720405b7b520d4f5832ebb96f0d55a2958886c  /usr/local/bin/actionlint
aef0df020a286d5e4de359529abdf513f8ecb861a33b55f32e2956380d1c6f77  /usr/local/bin/ast-grep
0ace40b41652344608f89967fe93c6caf4faae9a4df20423632c7efb02a4d4e1  /usr/local/bin/betterleaks
84b3bc11895b48aa39258850383bfaf66399dab97df905df446681303d9d6798  /usr/local/bin/biome
31f2fa7f889c9c0b8c930b51dc6b9f400a2770cc579fe536587895bd97b44ae2  /usr/local/bin/blinter
70d46fbf2e1df60b250d0954a2c6ef2cb57baa936b197a55a9c1b8de89d95c1d  /usr/local/bin/buf
bedd033b06f2563809855ec2a9950c7a81acea6cd82937fd2f124e2c1c5fc3d5  /usr/local/bin/checkmake
ca885d11cef0e0540d8e9ced7589871d394f38e55cf639c36958d0abc89168f0  /usr/local/bin/checkov
3655bc798f300951f2070fee411b337d626b0c3ae80c2d24c46ccac4595d4bf9  /usr/local/bin/corepack
65a4b17fa8b1d9ba72a3593d97c39325d3e05570981adfcce82fdb663048c836  /usr/local/bin/deadcode
cfd8c16319d8ebfd7849016ed381f239e5e26e4ea5d957a26e32c12813658f26  /usr/local/bin/dotenv-linter
d97060430e374350d6a7b901dd3d396db35a75e5587d4ca3f04975d6c80e82cc  /usr/local/bin/ember-template-lint
6280b95e2a6ab3b04be45cbd3b1627654be518e6a4da163ec0adcbba9cd5fcd8  /usr/local/bin/eslint
726357dbb8a84fb1dd2b7e3bc99b7231b31e2c9fa5be81359d922f1d184191b6  /usr/local/bin/flake8
840bce163ff63654d229423e145e04429244ea2f990b71f67a0426ec380dbc1a  /usr/local/bin/go
faca5753c4df7f0faea3cf07ba44b05c2cfebb1deb4662a8428d9c672e7de5bf  /usr/local/bin/gofmt
7009324a8aad93c1f84dce1c3cf61181bdd6b68e5f1b8b5d6971662258255050  /usr/local/bin/golangci-lint
4829cc01f3a74205b328a822c57b713ec629e828ea3012c9bc7bd66ac69d87b7  /usr/local/bin/gosec
ade3381a63d64043ca53472eee04f10849822d99e1b586afeb6635810a21c20a  /usr/local/bin/govulncheck
56de6d5e5ec427e17b74fa48d51271c7fc0d61244bf5c90e828aab8362d55010  /usr/local/bin/hadolint
f845cd479835fe512d192f1ecfe5136a4b559864f3430cf8fff9d02a88805547  /usr/local/bin/htmlhint
ea830a841005366b8a72e42550b44bb935769186eb8cb15a260f89fef451b8c2  /usr/local/bin/markdownlint
f8466652062fba385359d0b655ae9c8ae87d77f97f598ecdfd13fdf58b0c718e  /usr/local/bin/nilaway
ccacb2d6d87ba6d118b2bffc1ae33747a05cc5fc6b1f1ec4fc1d420b687e952d  /usr/local/bin/node
8e5f6f3429f8cdbe693cdc29904e9d5a7b127a494bd15c804bd54c7403bfcbe7  /usr/local/bin/npm
237adf8f3747cad8b9b62fcfd0d9c8d509a64e550337707f55100afcb79e8900  /usr/local/bin/npx
35f3f8223258dcf3ee43eb7f7f2ba89c180295fb9560a7064f7829519f320363  /usr/local/bin/oasdiff
dbbe3c2058dbe600c449a8ba22ea79a1643a6660658400090d0323a8d0d31147  /usr/local/bin/opengrep
e9aedca80c4f147d84fc82ef124f73e9f3d96b837319a6ba3b18eeba631e90e1  /usr/local/bin/osv-scanner
d582783ff7d6eb2b55a927b8582be4db407652bfe98272b5b1018a8aee06d20c  /usr/local/bin/oxc_language_server
6ad3c2c140bee36cd48281bf34c2129311bf08f20dd3ffd79e61250cb7282747  /usr/local/bin/oxlint
741b1a4dae20e805ee010c9cb996fa3250c3b580546942940f8c47d86e59f85e  /usr/local/bin/prisma-lint
e15189ef3ab953c477c11499a2a0c0e48708dcb308a79e982b4bb4a9b9c85216  /usr/local/bin/pylint
6c0a22fd2a7b466b142806778240d2733b1ff8da57efd45e3ff550e5e871515a  /usr/local/bin/react-doctor
17efdd40aadfaab7e7645df299f37168ed407c2e835a950512bfc9b1290ed4a4  /usr/local/bin/repomix
32dc81f4a1f981b3c17adb1d4a31ced02c67baaee59e7557cc86a2f57009df48  /usr/local/bin/regal
bc4a4145ff8a2caee4ef71e7f50e27b3d48bca60c1aceee8ad0ad6d434b97195  /usr/local/bin/ruff
c182acbf3fa611cce90325e99bd8f73c7b25675e81512c1b9e9a3e5e7a3c1ee0  /usr/local/bin/semgrep
f35ae15a4677945428bdfe61ccc297490d89dd1e544cc06317102637638c6deb  /usr/local/bin/shellcheck
ff3a8ca0a7e4c866fa0479bfd276ecc62fd4f96dfb19672e9be929c65803ce35  /usr/local/bin/smarty-lint
bb00ef702311e876018dae0eeaebc1f27d83a87a2d84b195db04d03dceb9df0c  /usr/local/bin/sqlfluff
600ec7d5e3f8702db4700ae8742fa7b3c32796d6238c8ef839f20f0d1c912c26  /usr/local/bin/squawk
fff129a9fdd70eea1aaa609c42277622bf5bbbac228e54d22858d3324eada025  /usr/local/bin/stylelint
e4ddec8edc5baff877c50c838b8f6ddbacd5d4cb5c1f04c0208e51ef61ef30b1  /usr/local/bin/sync-vuln-db
4e578524287ad18ffc9a5cea7d16a5344c24ebb454ee4d444487e4c594aae573  /usr/local/bin/tflint
6a972c69606c7b3ea4c6bdcc6fc9332ea9ad38381624310c1e85cc77345909f3  /usr/local/bin/trivy
835ea92a01c0b1d89896e62b25e1048dbe78f7b7ef085d0bba493306f2e43f6d  /usr/local/bin/trufflehog
316ef70e3fc6d2eeab0ae2469338247f8759206d1fc939cf6b9485a2b1e531f5  /usr/local/bin/vale
2f4b0ce14d94e6e07a100e68ad69d4360d1aa5d9f0cbd1b0293a396c4973e21b  /usr/local/bin/yamllint
c06223378c2ab666f26c279f731fb1d2cc132f1ae58e4bf32d7cf8252e9761e7  /usr/local/bin/zizmor
```
