# twinkle-rs

A Cloud-Build First Rust reimplementation of Twinkle Tray. The local workspace is
for authoring and review; compilation, linting, tests, and Windows artifacts are
produced by GitHub Actions on `windows-latest`.

## Phase 1 scope

Phase 1 is a single-crate probe foundation:

- `twinkle-core` enumerates active displays, builds a stable device-interface ID
  for each display, and acquires DDC/CI physical-monitor handles.
- DDC/CI VCP reads/writes are exposed through a RAII `PhysicalMonitor` wrapper.
- `examples/probe.rs` prints monitor metadata plus current/maximum brightness.

WMI laptop brightness, coalescing/debounce queues, hot-plug listeners,
configuration persistence, Tauri, tray UI, global hotkeys, automation, and
visual polish are intentionally deferred.

## Directory tree

Legend: `[P1]` created in Phase 1, `[P2+]` reserved and not yet present.

```text
twinkle-rs/
├── .github/
│   └── workflows/
│       └── build.yml                  [P1] CI: check, clippy, test, probe artifact
├── .gitignore                         [P1]
├── Cargo.toml                         [P1] workspace; members = twinkle-core only
├── README.md                          [P1]
└── crates/
    ├── twinkle-core/                  [P1] hardware layer (Phase 1 subset)
    │   ├── Cargo.toml                 [P1]
    │   ├── examples/
    │   │   └── probe.rs               [P1] CLI monitor/brightness probe
    │   └── src/
    │       ├── lib.rs                 [P1] public re-exports
    │       ├── error.rs               [P1] CoreError / Result
    │       ├── monitor.rs             [P1] enumeration + stable IDs
    │       ├── ddc.rs                 [P1] RAII DDC/CI VCP wrapper
    │       └── util.rs                [P1] UTF-16 helpers + unit tests
    ├── twinkle-config/                [P2+] config model, atomic persistence, schedules
    └── ...
├── src-tauri/                         [P3+] Tauri v2 host, tray, hotkeys, IPC
└── ui/                                [P3+] flyout panel and settings frontend
```

Phase 2 also adds WMI brightness, coalescing queues, and hot-plug/power
listeners inside `crates/twinkle-core`; those modules do not exist yet.

## Build and run (Windows / GitHub Actions)

CI runs, in order:

```text
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build -p twinkle-core --release --example probe
```

The resulting `probe.exe` is uploaded as the workflow artifact
`twinkle-rs-probe-windows`.

Run the probe locally after downloading and extracting the artifact:

```powershell
.\probe.exe
```

Example output shape:

```text
Found 2 active display(s):

[1] DELL U2720Q
    id: \\?\DISPLAY#DELA1B2#...#{...}
    gdi-name: \\.\DISPLAY1
    device-id: \\?\DISPLAY#DELA1B2#...#{...}
    primary: yes
    physical-monitors: 1
    brightness (VCP 0x10): 70 / 100 (max), 70%
```

Displays without a usable DDC/CI path are still listed and report why
brightness is unavailable.
