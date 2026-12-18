import Foundation
import Legacy
import PacelineCore

// swift run -c release Demo [fixtures dir]
let dir = URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "../fixtures/claude-usage")
let fixtures = Fixture.all(in: dir)
var failures = 0, lines = 0

func shared(_ answer: ClaudeUsageAnswer?) -> Shared? {
    guard let answer else { return nil }
    let outcome = switch answer.outcome {
    case .numbers: "numbers"
    case .empty: "empty"
    case .signedOut: "signed_out"
    }
    return Shared(outcome: outcome, windows: answer.windows.mapValues { Shared.Window(used: $0.used, resetsAt: $0.resetsAt) })
}

for fixture in fixtures {
    var ok = fixture.lines.count == fixture.expected.count
    if !ok { print("  \(fixture.name): \(fixture.lines.count) lines, \(fixture.expected.count) answers") }
    for (i, line) in fixture.lines.enumerated() where i < fixture.expected.count {
        lines += 1
        let rust = shared(try parseClaudeUsageLine(line: line, requestId: fixture.id))
        let swift = Shared.legacy(line: line, id: fixture.id)
        let want = Shared.expected(fixture.expected[i])
        if rust != swift || rust != want {
            ok = false
            print("  \(fixture.name) line \(i + 1): rust \(rust.map(\.description) ?? "nil") | swift \(swift.map(\.description) ?? "nil") | expected \(want.map(\.description) ?? "nil")")
        }
    }
    if !ok { failures += 1 }
    print("\(ok ? "PASS" : "FAIL")  \(fixture.name) (\(fixture.lines.count) lines): Rust = old Swift = expected")
}
print("\(fixtures.count - failures)/\(fixtures.count) fixtures, \(lines) lines")
exit(fixtures.count >= 7 && failures == 0 ? 0 : 1)
