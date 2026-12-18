import Foundation

// Copied from agentpet/Sources/Paceline/Fetch.swift (FreshLimits), unchanged
// apart from being public: usage(inLine:id:), windows(fromUsage:),
// outcome(ofEmptyUsage:) and the Outcome cases they use.
public enum FreshLimits {
    public enum Outcome: Sendable, Equatable {
        case saved
        case empty      // it answered, with no numbers in it
        case signedOut  // it answered with no numbers, no plan and rate limits not available: logged out
        case failed     // not installed, timed out, or nothing to read
    }

    /// The outcome of a `get_usage` answer that had no numbers. Signed out only
    /// when it says so plainly: `rate_limits_available` false and
    /// `subscription_type` null, both there. Missing fields (an older CLI) are empty.
    public static func outcome(ofEmptyUsage response: [String: Any]) -> Outcome {
        guard let available = response["rate_limits_available"] as? NSNumber,
              CFGetTypeID(available) == CFBooleanGetTypeID(), !available.boolValue,
              response["subscription_type"] is NSNull else { return .empty }
        return .signedOut
    }

    public static func windows(fromUsage limits: [String: Any]) -> [String: Any]? {
        let iso = ISO8601DateFormatter(), fractions = ISO8601DateFormatter()
        fractions.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        var named = limits
        let scoped = limits["model_scoped"] as? [[String: Any]] ?? []
        named["seven_day_fable"] = scoped.first { ($0["display_name"] as? String)?.lowercased() == "fable" }
        var out: [String: Any] = [:]
        for key in ["five_hour", "seven_day", "seven_day_fable"] {
            guard let window = named[key] as? [String: Any], let used = (window["utilization"] as? NSNumber)?.doubleValue else { continue }
            var entry: [String: Any] = ["used": used]
            if let stamp = window["resets_at"] as? String, let date = fractions.date(from: stamp) ?? iso.date(from: stamp) {
                entry["resets_at"] = date.timeIntervalSince1970
            }
            out[key] = entry
        }
        return out.isEmpty ? nil : out
    }

    /// The whole `get_usage` answer from a `control_response` line answering `id`, if this is it.
    public static func usage(inLine line: Data, id: String) -> [String: Any]? {
        guard let message = (try? JSONSerialization.jsonObject(with: line)) as? [String: Any],
              message["type"] as? String == "control_response",
              let response = message["response"] as? [String: Any], response["request_id"] as? String == id else { return nil }
        return response["response"] as? [String: Any] ?? [:]
    }
}

/// One answer in the shared shape: outcome "numbers" | "empty" | "signed_out",
/// windows key → (used, resets_at).
public struct Shared: Equatable, CustomStringConvertible {
    public var outcome: String
    public var windows: [String: Window]
    public struct Window: Equatable {
        public var used: Double
        public var resetsAt: Double?
        public init(used: Double, resetsAt: Double?) { self.used = used; self.resetsAt = resetsAt }
        public static func == (a: Window, b: Window) -> Bool {
            abs(a.used - b.used) < 1e-9 && (a.resetsAt == nil) == (b.resetsAt == nil)
                && abs((a.resetsAt ?? 0) - (b.resetsAt ?? 0)) < 1e-6
        }
    }
    public init(outcome: String, windows: [String: Window]) { self.outcome = outcome; self.windows = windows }
    public var description: String {
        "\(outcome) " + windows.keys.sorted().map { k in "\(k)=\(windows[k]!.used)@\(windows[k]!.resetsAt.map { String($0) } ?? "nil")" }.joined(separator: ",")
    }

    /// The old Swift path, as `ask` and SelfTest's `answer` use it.
    public static func legacy(line: String, id: String) -> Shared? {
        guard let usage = FreshLimits.usage(inLine: Data(line.utf8), id: id) else { return nil }
        guard let windows = FreshLimits.windows(fromUsage: usage["rate_limits"] as? [String: Any] ?? [:]) else {
            return Shared(outcome: FreshLimits.outcome(ofEmptyUsage: usage) == .signedOut ? "signed_out" : "empty", windows: [:])
        }
        var out: [String: Window] = [:]
        for (key, value) in windows {
            let entry = value as! [String: Any]
            out[key] = Window(used: entry["used"] as! Double, resetsAt: entry["resets_at"] as? Double)
        }
        return Shared(outcome: "numbers", windows: out)
    }

    /// expected.json's answer.
    public static func expected(_ json: Any) -> Shared? {
        guard let answer = json as? [String: Any] else { return nil }
        var out: [String: Window] = [:]
        for (key, value) in answer["windows"] as? [String: [String: Any]] ?? [:] {
            out[key] = Window(used: (value["used"] as! NSNumber).doubleValue, resetsAt: (value["resets_at"] as? NSNumber)?.doubleValue)
        }
        return Shared(outcome: answer["outcome"] as! String, windows: out)
    }
}

/// Each fixture: name, request id, its lines (split on "\n", minus the empty one
/// after the last newline) and expected answers.
public struct Fixture {
    public let name: String, id: String, lines: [String], expected: [Any]
    public static func all(in dir: URL) -> [Fixture] {
        let names = ((try? FileManager.default.contentsOfDirectory(atPath: dir.path)) ?? [])
            .filter { $0.hasSuffix(".jsonl") }.sorted()
        return names.map { file in
            let name = String(file.dropLast(".jsonl".count))
            var lines = (try! String(contentsOf: dir.appendingPathComponent(file), encoding: .utf8)).components(separatedBy: "\n")
            if lines.last == "" { lines.removeLast() }
            let expected = try! JSONSerialization.jsonObject(with: Data(contentsOf: dir.appendingPathComponent(name + ".expected.json")),
                                                             options: .fragmentsAllowed) as! [String: Any]
            return Fixture(name: name, id: expected["request_id"] as! String, lines: lines, expected: expected["answers"] as! [Any])
        }
    }
}
