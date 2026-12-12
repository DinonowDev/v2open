# CLAUDE.md

Guidance for Claude (and other coding agents) working in this repository. Git flow rules live in [AGENTS.md](AGENTS.md) and [docs/git-flow.fa.md](docs/git-flow.fa.md); follow them before any edit.

## What this is

V2Open is a VPN/proxy client for macOS and Android (more platforms later), all sharing one Rust core.

- `native/core/` — Rust core (`v2core`). All app logic is behind one RPC entry point: `Core::call(method, args)` in `src/app.rs`, exposed to Swift through the C ABI in `src/lib.rs` (`v2_init` / `v2_call` / `v2_free`, envelope `{ok, data | error}`).
- `macos-app/Sources/` — SwiftUI app. Views call the core through `V2RPC.swift`; there is no business logic in views that is not also in Rust.
- `macos-app/PacketTunnel/` — Network Extension.
- `mobile/android/` — Kotlin + Jetpack Compose Android app; calls the same core over JNI (`native/core/src/android.rs`, `core/V2Core.kt`). See [mobile/android/README.md](mobile/android/README.md).
- `binaries/macos/` — bundled engines (sing-box, xray, openvpn, …), tracked in git.
- `docs/` — contributor and user docs. RPC reference: [docs/rpc.md](docs/rpc.md). Testing: [docs/testing.md](docs/testing.md).

## Commands

```bash
./scripts/test.sh            # full gate: docs + Swift + RPC smoke + E2E + cargo test
./scripts/test-e2e.sh        # loopback E2E only (real sing-box, no internet/root)
./scripts/test-ui.sh         # automated UI screenshots of every screen (EN, FA/RTL, light)
./scripts/test-swift.sh      # Swift helper tests (swiftc, no Xcode project)
./scripts/check-docs.sh      # locales + version copies
(cd native && cargo test -p v2core <filter>)
./dev-macos.sh run           # build and run the app
```

## Rule: every feature ships on every platform (mandatory)

Every feature, setting, UI flow or behaviour change must land on **all platforms we ship** — today macOS (`macos-app/`) and Android (`mobile/android/`), and any platform added later (iOS, Windows, Linux, …) — in the **same branch/PR**.

- Put the logic in the Rust core (`native/core`) and expose it as an RPC, so each platform only adds UI and platform glue. Do not implement business logic twice in Swift and Kotlin.
- Add the UI on each platform, matching the existing design (Android mirrors the Mac screens 1:1; same locale keys from `macos-app/Resources/Locales`).
- If something is genuinely impossible on a platform (e.g. no local SOCKS/HTTP listeners on the phone, macOS-only system proxy), say so in the PR, note it in [docs/user-guide.md](docs/user-guide.md) and the platform's README status table, and hide the control there instead of showing a broken one.
- If a platform part can't be finished in the same PR, say so explicitly and add it to that platform's roadmap (e.g. [mobile/android/ROADMAP.md](mobile/android/ROADMAP.md)); never leave it silent.
- Build and check each platform you touched (`./dev-macos.sh run`; `cd mobile/android && ./build-core.sh && ./gradlew assembleDebug`).

> خلاصه (فارسی): هر قابلیتی که اضافه یا تغییر می‌دهیم باید در همان برنچ/PR برای **همهٔ پلتفرم‌ها** (الان مک و اندروید، و هر دیوایسی که بعداً اضافه شود) پیاده شود. منطق در هستهٔ Rust، و هر پلتفرم فقط UI خودش. اگر روی پلتفرمی ممکن نیست یا عقب افتاد، صریح بگو و در داک/رودمپ ثبت کن.

## Rule: every change ships with tests and docs (mandatory)

Whenever you **add, change, rename or remove** a feature, setting, RPC method, parser, UI flow or behaviour, update in the **same branch/PR**:

1. **Tests**
   - Rust logic → a unit test in the module or an integration test in `native/core/tests/`.
   - New/changed RPC method → a test that calls it through `core.call(...)` (see `tests/rpc_*.rs`), including its error strings.
   - Anything that affects connecting, routing or traffic → extend the loopback E2E tests (`tests/e2e_proxy_connect.rs`, `tests/e2e_ffi_journey.rs`).
   - Pure Swift helper → a `check(...)` line in `macos-app/Tests/SwiftTests.swift` (add the source file to `scripts/test-swift.sh` if new).
   - New or changed screen → add it to `UISnapshot.allStacked` if it is a pushed page, run `./scripts/test-ui.sh` and look at its PNGs (EN, FA/RTL, light).
   - Slow RPC (network, shell commands, engine binaries) → split it in `app/offlock.rs` so it does not hold the core lock, call it with `Model.callAsync` from Swift, and extend `tests/ffi_lock_release.rs`.
   - Removed feature → delete or update its tests; never leave tests asserting old behaviour.
   - Bug fix → a test that fails without the fix.
2. **Docs**
   - [CHANGELOG.md](CHANGELOG.md) `[Unreleased]` entry.
   - [docs/rpc.md](docs/rpc.md) for RPC changes (args, result, stable error strings).
   - [docs/user-guide.md](docs/user-guide.md) for anything a user sees; settings tables for new/changed settings.
   - [docs/testing.md](docs/testing.md) when you add a test file, script or manual E2E check.
   - Locale keys in `macos-app/Resources/Locales` for every new UI string (all languages; `check-docs.sh` enforces it).
   - [docs/architecture.md](docs/architecture.md) when module boundaries or data flow change.
3. Run `./scripts/test.sh` and make it pass before asking for review. Do not mark a task done with failing or skipped tests unless you say so explicitly.

> خلاصه (فارسی): هر فیچری که اضافه، تغییر یا حذف شود، باید در همان برنچ/PR **تست‌ها** (یونیت، RPC، و در صورت ربط به اتصال/روتینگ، تست E2E) و **داکیومنت‌ها** (CHANGELOG، rpc.md، user-guide، testing.md، کلیدهای locale) هم مطابقش به‌روز شوند و `./scripts/test.sh` سبز باشد.

## Test conventions

- Use `tests/common/core_harness.rs` (`open_core`, `import_links`, `state`, …): each core gets its own temp folder. Never use `~/Library/Application Support/V2Open` outside `#[ignore]` live tests.
- E2E tests use only loopback (`tests/common/e2e.rs`): a local sing-box Shadowsocks server, a local HTTP target, proxy mode with `apply_system_proxy = false`. Wrap each in `let _serial = serial();`.
- No real share links, paid accounts, or internet in non-ignored tests. Use `example.com` and the sample UUID.
- Tests must pass in parallel (default `cargo test`); no fixed ports, no shared temp paths.

## Code conventions

- Never run slow work on the main thread or under the core lock: views use `model.callAsync` for anything that can take more than a few ms; `./scripts/test-ui.sh` fails on frozen pages.
- `native/core/src/app.rs` keeps `Core`, `dispatch` and connect; put area code in `native/core/src/app/<area>.rs`.

- Keep RPC error strings stable; the UI and tests match on them.
- New settings: add to `defaults()` in `app.rs`, migrate in `migrate.rs` if needed, and document them.
- Don't put `@main` files under `macos-app/Sources/`.
