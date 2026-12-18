// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "PacelineCoreDemo",
    platforms: [.macOS(.v14)],
    targets: [
        // Built by scripts/build-mac.sh: universal static lib + header + module.modulemap.
        .binaryTarget(name: "paceline_coreFFI", path: "paceline_coreFFI.xcframework"),
        // UniFFI's generated Swift (copied in by the script).
        .target(name: "PacelineCore", dependencies: ["paceline_coreFFI"],
                swiftSettings: [.swiftLanguageMode(.v5)]),
        // Paceline's Swift parser, copied from Fetch.swift.
        .target(name: "Legacy"),
        // Reads every fixture through Rust and through the old Swift, compares.
        .executableTarget(name: "Demo", dependencies: ["PacelineCore", "Legacy"]),
        // The same program without Rust, to measure what Rust adds.
        .executableTarget(name: "Baseline", dependencies: ["Legacy"]),
    ]
)
