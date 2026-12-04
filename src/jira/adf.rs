use serde_json::Value;

/// Flattens an Atlassian Document Format tree to plain text.
pub fn to_text(node: &Value) -> String {
    let mut out = String::new();
    walk(node, &mut out);
    out.trim().to_string()
}

fn walk(node: &Value, out: &mut String) {
    if let Some(text) = node["text"].as_str() {
        out.push_str(text);
    }
    match node["type"].as_str() {
        Some("hardBreak") => out.push('\n'),
        Some("mention") => out.push_str(node["attrs"]["text"].as_str().unwrap_or_default()),
        _ => {}
    }
    for child in node["content"].as_array().into_iter().flatten() {
        walk(child, out);
    }
    if matches!(
        node["type"].as_str(),
        Some("paragraph" | "heading" | "listItem" | "codeBlock" | "blockquote")
    ) {
        out.push('\n');
    }
}
