//! 统一输出：人类可读文本 / JSON，以及进程退出码约定。

use serde_json::Value;

pub enum Out {
    Text(String),
    Json(Value),
}

/// 默认人类可读；`--json` 时输出 JSON。
pub fn emit(out: Out, json: bool) {
    match out {
        Out::Text(s) => println!("{s}"),
        Out::Json(v) => {
            if json {
                println!("{}", serde_json::to_string_pretty(&v).unwrap_or_else(|_| "null".into()));
            } else {
                // 非 JSON 模式下仍尽量给人看的摘要
                println!("{}", summarize(&v));
            }
        }
    }
}

fn summarize(v: &Value) -> String {
    match v {
        Value::Object(m) => {
            let mut lines = Vec::new();
            for (k, val) in m {
                if val.is_object() || val.is_array() {
                    lines.push(format!("{k}: {}", serde_json::to_string(val).unwrap_or_default()));
                } else if let Some(s) = val.as_str() {
                    lines.push(format!("{k}: {s}"));
                } else {
                    lines.push(format!("{k}: {val}"));
                }
            }
            lines.join("\n")
        }
        Value::Array(a) => a
            .iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join("\n"),
        other => other.to_string(),
    }
}

/// 成功但无输出时打印。
pub fn ok(msg: impl AsRef<str>, json: bool) {
    if json {
        println!("{}", serde_json::json!({"ok": true, "message": msg.as_ref()}));
    } else {
        println!("{}", msg.as_ref());
    }
}

/// 打印错误到 stderr 并返回非零退出码。
pub fn fail(msg: impl AsRef<str>, json: bool) -> i32 {
    if json {
        eprintln!("{}", serde_json::json!({"ok": false, "error": msg.as_ref()}));
    } else {
        eprintln!("错误: {}", msg.as_ref());
    }
    1
}
