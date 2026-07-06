use crate::error::{AgentCtlError, Result};
use crate::store::extract_variables;
use serde_json::Value;
use std::collections::HashMap;

/// Render a prompt template with `{variable}` placeholders.
pub fn render_template(template: &str, variables: &Value) -> Result<String> {
    let map = value_to_map(variables)?;
    let mut output = template.to_string();
    for var in extract_variables(template) {
        let replacement = map.get(&var).map(value_to_string).unwrap_or_default();
        output = output.replace(&format!("{{{var}}}"), &replacement);
    }
    Ok(output)
}

fn value_to_map(value: &Value) -> Result<HashMap<String, Value>> {
    match value {
        Value::Object(map) => Ok(map.iter().map(|(k, v)| (k.clone(), v.clone())).collect()),
        Value::Null => Ok(HashMap::new()),
        _ => Err(AgentCtlError::Validation(
            "variables must be a JSON object".into(),
        )),
    }
}

fn value_to_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn renders_placeholders() {
        let out = render_template(
            "Hello {name}, role: {role}",
            &json!({"name": "Ada", "role": "engineer"}),
        )
        .unwrap();
        assert_eq!(out, "Hello Ada, role: engineer");
    }

    #[test]
    fn missing_vars_become_empty() {
        let out = render_template("Hi {missing}", &json!({})).unwrap();
        assert_eq!(out, "Hi ");
    }
}
