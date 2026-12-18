import Foundation
import Legacy

// The Demo without Rust: only the old Swift against expected. For size comparison.
let dir = URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "../fixtures/claude-usage")
var failures = 0
for fixture in Fixture.all(in: dir) {
    let ok = fixture.lines.count == fixture.expected.count
        && zip(fixture.lines, fixture.expected).allSatisfy { Shared.legacy(line: $0, id: fixture.id) == Shared.expected($1) }
    if !ok { failures += 1 }
    print("\(ok ? "PASS" : "FAIL")  \(fixture.name)")
}
exit(failures == 0 ? 0 : 1)
