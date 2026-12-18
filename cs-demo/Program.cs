// Reads every fixtures/claude-usage/*.jsonl through the Rust dylib and compares
// each line's answer with *.expected.json (same rules as the Rust and Swift tests).
using System.Text.Json;
using uniffi.paceline_core;

var dir = args.Length > 0 ? args[0] : Path.Combine("..", "fixtures", "claude-usage");
var files = Directory.GetFiles(dir, "*.jsonl").OrderBy(f => f, StringComparer.Ordinal).ToArray();
int failures = 0, lines = 0;

foreach (var file in files)
{
    var name = Path.GetFileNameWithoutExtension(file);
    using var expected = JsonDocument.Parse(File.ReadAllText(Path.Combine(dir, name + ".expected.json")));
    var id = expected.RootElement.GetProperty("request_id").GetString()!;
    var answers = expected.RootElement.GetProperty("answers").EnumerateArray().ToArray();
    var text = File.ReadAllText(file).Split('\n').ToList();
    if (text.Count > 0 && text[^1] == "") text.RemoveAt(text.Count - 1);

    var ok = text.Count == answers.Length;
    if (!ok) Console.WriteLine($"  {name}: {text.Count} lines, {answers.Length} answers");
    for (int i = 0; i < Math.Min(text.Count, answers.Length); i++)
    {
        lines++;
        var got = PacelineCoreMethods.ParseClaudeUsageLine(text[i], id);
        var why = Compare(got, answers[i]);
        if (why != null) { ok = false; Console.WriteLine($"  {name} line {i + 1}: {why}"); }
    }
    if (!ok) failures++;
    Console.WriteLine($"{(ok ? "PASS" : "FAIL")}  {name} ({text.Count} lines): Rust via C# = expected");
}
Console.WriteLine($"{files.Length - failures}/{files.Length} fixtures, {lines} lines");
return files.Length >= 7 && failures == 0 ? 0 : 1;

static string? Compare(ClaudeUsageAnswer? got, JsonElement want)
{
    if (want.ValueKind == JsonValueKind.Null) return got == null ? null : $"got {got.Outcome}, want null";
    if (got == null) return "got null";
    var outcome = got.Outcome switch
    {
        UsageOutcome.Numbers => "numbers",
        UsageOutcome.Empty => "empty",
        UsageOutcome.SignedOut => "signed_out",
        _ => "?",
    };
    if (outcome != want.GetProperty("outcome").GetString()) return $"outcome {outcome}, want {want.GetProperty("outcome")}";
    var windows = want.GetProperty("windows").EnumerateObject().ToArray();
    if (windows.Length != got.Windows.Count) return $"{got.Windows.Count} windows, want {windows.Length}";
    foreach (var w in windows)
    {
        if (!got.Windows.TryGetValue(w.Name, out var g)) return $"no {w.Name}";
        if (Math.Abs(g.Used - w.Value.GetProperty("used").GetDouble()) > 1e-9) return $"{w.Name}.used {g.Used}";
        var r = w.Value.GetProperty("resets_at");
        double? want_r = r.ValueKind == JsonValueKind.Null ? null : r.GetDouble();
        if (want_r is null != g.ResetsAt is null || (want_r is double a && g.ResetsAt is double b && Math.Abs(a - b) > 1e-6))
            return $"{w.Name}.resets_at {g.ResetsAt}, want {want_r}";
    }
    return null;
}
