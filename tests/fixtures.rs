//! Every fixtures/claude-usage/*.jsonl, line by line, against its *.expected.json.
//! The Swift and C# demos read the same files with the same rules.

use paceline_core::{parse_claude_usage_line, ClaudeUsageAnswer, UsageOutcome};
use serde_json::Value;
use std::path::Path;

/// Lines of a .jsonl file: split on "\n", without the empty one after the last newline.
fn lines(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    if lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

fn same(got: &Option<ClaudeUsageAnswer>, want: &Value) -> Result<(), String> {
    match (got, want) {
        (None, Value::Null) => Ok(()),
        (Some(answer), Value::Object(want)) => {
            let outcome = match answer.outcome {
                UsageOutcome::Numbers => "numbers",
                UsageOutcome::Empty => "empty",
                UsageOutcome::SignedOut => "signed_out",
            };
            if want["outcome"] != outcome {
                return Err(format!("outcome {outcome}, want {}", want["outcome"]));
            }
            let windows = want["windows"].as_object().unwrap();
            if windows.len() != answer.windows.len() {
                return Err(format!("windows {:?}, want {windows:?}", answer.windows));
            }
            for (key, w) in windows {
                let Some(g) = answer.windows.get(key) else { return Err(format!("no {key}")) };
                if (g.used - w["used"].as_f64().unwrap()).abs() > 1e-9 {
                    return Err(format!("{key}.used {}, want {}", g.used, w["used"]));
                }
                match (g.resets_at, w["resets_at"].as_f64()) {
                    (None, None) => {}
                    (Some(a), Some(b)) if (a - b).abs() < 1e-6 => {}
                    (a, b) => return Err(format!("{key}.resets_at {a:?}, want {b:?}")),
                }
            }
            Ok(())
        }
        _ => Err(format!("got {got:?}, want {want}")),
    }
}

#[test]
fn every_fixture_matches_its_expected_answers() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/claude-usage");
    let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "jsonl")).collect();
    files.sort();
    assert!(files.len() >= 7, "expected at least 7 fixtures, found {}", files.len());
    let mut failures = Vec::new();
    for file in &files {
        let name = file.file_stem().unwrap().to_string_lossy().to_string();
        let expected: Value = serde_json::from_str(&std::fs::read_to_string(dir.join(format!("{name}.expected.json"))).unwrap()).unwrap();
        let id = expected["request_id"].as_str().unwrap();
        let answers = expected["answers"].as_array().unwrap();
        let lines = lines(&std::fs::read_to_string(file).unwrap());
        if lines.len() != answers.len() {
            failures.push(format!("{name}: {} lines, {} answers", lines.len(), answers.len()));
            continue;
        }
        for (i, (line, want)) in lines.iter().zip(answers).enumerate() {
            if let Err(why) = same(&parse_claude_usage_line(line.clone(), id.to_string()).unwrap(), want) {
                failures.push(format!("{name} line {}: {why}", i + 1));
            }
        }
        println!("PASS  {name} ({} lines)", lines.len());
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
