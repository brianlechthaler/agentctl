use crate::error::{AgentCtlError, Result};
use crate::models::ToolDefinition;
use serde_json::Value;

/// Execute a built-in tool by name.
pub fn execute_builtin(name: &str, args: &Value) -> Result<String> {
    match name {
        "calculator" => {
            let expr = args
                .get("expression")
                .and_then(|v| v.as_str())
                .ok_or_else(|| AgentCtlError::Validation("missing expression".into()))?;
            evaluate_expression(expr)
        }
        "datetime" => {
            let tz = args
                .get("timezone")
                .and_then(|v| v.as_str())
                .unwrap_or("UTC");
            Ok(chrono::Utc::now()
                .format("%Y-%m-%d %H:%M:%S UTC")
                .to_string()
                + &format!(" (requested tz: {tz})"))
        }
        "echo" => {
            let text = args
                .get("text")
                .and_then(|v| v.as_str())
                .ok_or_else(|| AgentCtlError::Validation("missing text".into()))?;
            Ok(text.to_string())
        }
        other => Err(AgentCtlError::NotFound(format!("builtin tool {other}"))),
    }
}

pub fn execute_tool(tool: &ToolDefinition, args: &Value) -> Result<String> {
    if let Some(ref builtin) = tool.builtin {
        execute_builtin(builtin, args)
    } else {
        Err(AgentCtlError::Validation(format!(
            "custom tool '{}' has no runtime handler; register a builtin or use agent tools via rig",
            tool.name
        )))
    }
}

/// Safe evaluation of basic arithmetic expressions (no external deps).
fn evaluate_expression(expr: &str) -> Result<String> {
    let expr = expr.replace(' ', "");
    if expr.is_empty() {
        return Err(AgentCtlError::Validation("empty expression".into()));
    }
    if !expr
        .chars()
        .all(|c| c.is_ascii_digit() || "+-*/().".contains(c))
    {
        return Err(AgentCtlError::Validation(
            "expression contains invalid characters".into(),
        ));
    }
    let result = eval_expr(&expr).map_err(AgentCtlError::Validation)?;
    Ok(result.to_string())
}

fn eval_expr(expr: &str) -> std::result::Result<f64, String> {
    let mut chars = expr.chars().peekable();
    let val = parse_expr(&mut chars)?;
    if chars.peek().is_some() {
        return Err("trailing characters".into());
    }
    Ok(val)
}

fn parse_expr(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
) -> std::result::Result<f64, String> {
    let mut val = parse_term(chars)?;
    while let Some(&op) = chars.peek() {
        if op == '+' || op == '-' {
            chars.next();
            let rhs = parse_term(chars)?;
            val = if op == '+' { val + rhs } else { val - rhs };
        } else {
            break;
        }
    }
    Ok(val)
}

fn parse_term(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
) -> std::result::Result<f64, String> {
    let mut val = parse_factor(chars)?;
    while let Some(&op) = chars.peek() {
        if op == '*' || op == '/' {
            chars.next();
            let rhs = parse_factor(chars)?;
            val = if op == '*' {
                val * rhs
            } else if rhs == 0.0 {
                return Err("division by zero".into());
            } else {
                val / rhs
            };
        } else {
            break;
        }
    }
    Ok(val)
}

fn parse_factor(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
) -> std::result::Result<f64, String> {
    if chars.peek() == Some(&'(') {
        chars.next();
        let val = parse_expr(chars)?;
        if chars.next() != Some(')') {
            return Err("missing closing paren".into());
        }
        return Ok(val);
    }
    let mut num_str = String::new();
    if chars.peek() == Some(&'-') {
        num_str.push(chars.next().unwrap());
    }
    while let Some(&c) = chars.peek() {
        if c.is_ascii_digit() || c == '.' {
            num_str.push(chars.next().unwrap());
        } else {
            break;
        }
    }
    if num_str.is_empty() || num_str == "-" {
        return Err("expected number".into());
    }
    num_str
        .parse::<f64>()
        .map_err(|e| format!("invalid number: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn calculator_adds() {
        let out = execute_builtin("calculator", &json!({"expression": "2 + 3"})).unwrap();
        assert_eq!(out, "5");
    }

    #[test]
    fn echo_returns_text() {
        let out = execute_builtin("echo", &json!({"text": "hello"})).unwrap();
        assert_eq!(out, "hello");
    }

    #[test]
    fn datetime_returns_string() {
        let out = execute_builtin("datetime", &json!({})).unwrap();
        assert!(!out.is_empty());
    }
}
