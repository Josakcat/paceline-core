# paceline-core (trial)

Step 1 of a shared Rust core for Paceline on Mac (Swift) and Windows (C#).
This is a test, not the move itself: one function, called from both languages
through UniFFI.

```
parse_claude_usage_line(line, request_id) throws -> ClaudeUsageAnswer?
```

It is ported from `FreshLimits.usage(inLine:id:)`, `windows(fromUsage:)` and
`outcome(ofEmptyUsage:)` in Paceline's `Fetch.swift`, and must give the same
results. The `throws` is only there for panics. UniFFI wraps a non-throwing
Swift call in `try!`, so a Rust panic would crash the app. With a throwing
function it arrives as `UniffiInternalError.rustPanic` in Swift and as
`PanicException` in C#.

## Versions (pinned)

- uniffi `=0.32.2`. Don't move to 0.33 until uniffi-bindgen-cs supports it.
- uniffi-bindgen-cs `v0.12.1+v0.32.2`:
  `cargo install --git https://github.com/NordSecurity/uniffi-bindgen-cs --tag v0.12.1+v0.32.2`
- Rust stable with the `aarch64-apple-darwin` and `x86_64-apple-darwin` targets.
- .NET 8 SDK (`~/.dotnet/dotnet`).

Cargo builds go to `~/Library/Caches/paceline-core`, because this repo is on
iCloud Desktop.

## Test

The fixtures in `fixtures/claude-usage/` are used by all three checks. Each
`*.jsonl` file is read line by line, split on `\n` without the empty line after
the last newline. Line N must give `answers[N]` in its `*.expected.json`: either
`null` or `{outcome, windows}`. A `resets_at` value has millisecond precision,
the same as Apple's ISO8601DateFormatter.

```sh
CARGO_TARGET_DIR=~/Library/Caches/paceline-core/target cargo test

scripts/build-mac.sh   # universal .a → swift-demo/paceline_coreFFI.xcframework + Swift bindings
cd swift-demo && swift build -c release --arch arm64 --arch x86_64
.build/out/Products/Release/Demo ../fixtures/claude-usage   # Rust = old Swift = expected

scripts/build-cs.sh    # host dylib + cs-demo/generated/paceline_core.cs
cd cs-demo && ~/.dotnet/dotnet build -c Release && ~/.dotnet/dotnet bin/Release/net8.0/cs-demo.dll
```

`swift-demo` also builds `Baseline`, which is the same program without Rust,
for measuring how much size Rust adds.

## Notes

- `scripts/build-mac.sh` passes `--no-format` to uniffi-bindgen. Without it,
  uniffi runs Xcode 27.3's `swift-format`, which spins at 100% CPU without
  finishing.
- The generated Swift is compiled in Swift 5 language mode (`PacelineCore`
  target).
- The Rust date parser copies the formats the CLI sends: fractions cut to
  milliseconds, and the zone as `Z`, `±HH:MM`, `±HHMM` or `±HH`. Apple's
  formatter also accepts leading spaces and trailing junk. The Rust parser
  doesn't.
- There's no Windows DLL here. It has to be built on Windows or in CI, not with
  cargo-xwin.
