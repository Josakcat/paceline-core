# paceline-core

The shared core of [Paceline](https://github.com/Josakcat/paceline), the
menu-bar meter for how much of each AI plan is left. Paceline on Mac (Swift)
calls this Rust library. The Windows version (C#), which isn't out yet, is
meant to use it too, so a file format is read the same way on both. The
bindings are made with [UniFFI](https://github.com/mozilla/uniffi-rs).

Like Paceline, it only reads text it is given. It opens no files, makes no
network calls and handles no tokens.

MIT license.

## What it does

One function so far:

```
parse_claude_usage_line(line, request_id) throws -> ClaudeUsageAnswer?
```

It reads one stream-json line from `claude -p`. If the line is the `get_usage`
answer to `request_id`, it returns the limit windows (`five_hour`,
`seven_day`, `seven_day_fable`: percent used and when each resets) and what
the answer means: `numbers`, `empty` (a 429, no network, an older CLI) or
`signedOut`. Any other line, another id or broken JSON gives no answer.

The `throws` is only there for panics. UniFFI wraps a non-throwing Swift call
in `try!`, so a Rust panic would end the app. With a throwing function it
arrives as `UniffiInternalError.rustPanic` in Swift and as `PanicException`
in C#.

It was ported from Paceline's Swift reader (`FreshLimits` in `Fetch.swift`)
and gives the same results.

## Pinned versions

- uniffi `=0.32.2`. Don't move to 0.33 until uniffi-bindgen-cs supports it.
- uniffi-bindgen-cs `v0.12.1+v0.32.2` (for the C# bindings only).

Paceline's Mac app pins the core by git tag in its `CORE_REF` file and keeps
the generated Swift binding in its own repo. Its `scripts/sync-core.sh` stops
if a build of this core makes a different binding.

## What you need

- Rust stable, from [rustup](https://rustup.rs):
  ```sh
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  rustup target add aarch64-apple-darwin x86_64-apple-darwin
  ```
- For the Mac build: Xcode or its command line tools (`lipo`, `xcodebuild`).
- For the C# build: the .NET 8 SDK and uniffi-bindgen-cs:
  ```sh
  cargo install --git https://github.com/NordSecurity/uniffi-bindgen-cs --tag v0.12.1+v0.32.2
  ```

## Build and test

Builds go to `./target`. Set `CARGO_TARGET_DIR` to put them somewhere else,
for example when the repo is in a synced folder.

```sh
cargo test             # the unit tests and every fixture

scripts/build-mac.sh   # universal .a (arm64 + x86_64) → paceline_coreFFI.xcframework + Swift binding
cd swift-demo && swift build -c release --arch arm64 --arch x86_64
.build/out/Products/Release/Demo ../fixtures/claude-usage   # Rust = old Swift = expected

scripts/build-cs.sh    # host dylib + cs-demo/generated/paceline_core.cs
cd cs-demo && dotnet build -c Release && dotnet bin/Release/net8.0/cs-demo.dll
```

`scripts/build-mac.sh` leaves the xcframework and the Swift binding in
`$CARGO_TARGET_DIR/mac` (or `PACELINE_CORE_OUT`) and copies them into
`swift-demo`. `swift-demo` also builds `Baseline`, the same program without
Rust, to measure how much size Rust adds.

## Fixtures

The files in `fixtures/claude-usage/` are used by `cargo test`, the Swift demo,
the C# demo and Paceline's own self-test. Each `*.jsonl` file is read line by
line, split on `\n` without the empty line after the last newline. Line N must
give `answers[N]` in its `*.expected.json`: either `null` or
`{outcome, windows}`. A `resets_at` value has millisecond precision, the same
as Apple's ISO8601DateFormatter.

## Notes

- `scripts/build-mac.sh` passes `--no-format` to uniffi-bindgen. Without it,
  uniffi runs Xcode's `swift-format`, which can spin at 100% CPU without
  finishing.
- The generated Swift is compiled in Swift 5 language mode.
- The date parser takes the formats the CLI sends: fractions cut to
  milliseconds, and the zone as `Z`, `±HH:MM`, `±HHMM` or `±HH`. Apple's
  formatter also accepts leading spaces and trailing junk. This parser doesn't.
- There's no Windows DLL build here yet. It has to be built on Windows or in
  CI, not with cargo-xwin.
