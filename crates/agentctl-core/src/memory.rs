use crate::models::{Message, MessageRole};

/// Format conversation messages as context for the LLM prompt.
pub fn format_history(messages: &[Message], max_messages: usize) -> Vec<(String, String)> {
    let start = messages.len().saturating_sub(max_messages);
    messages[start..]
        .iter()
        .filter(|m| m.role != MessageRole::System)
        .map(|m| {
            let role = match m.role {
                MessageRole::User => "User",
                MessageRole::Assistant => "Assistant",
                MessageRole::Tool => "Tool",
                MessageRole::System => "System",
            };
            (role.to_string(), m.content.clone())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use uuid::Uuid;

    fn msg(role: MessageRole, content: &str) -> Message {
        Message {
            id: Uuid::new_v4(),
            conversation_id: Uuid::new_v4(),
            role,
            content: content.into(),
            created_at: Utc::now(),
        }
    }

    #[test]
    fn limits_history_length() {
        let messages = vec![
            msg(MessageRole::User, "1"),
            msg(MessageRole::Assistant, "2"),
            msg(MessageRole::User, "3"),
        ];
        let hist = format_history(&messages, 2);
        assert_eq!(hist.len(), 2);
        assert_eq!(hist[0].1, "2");
    }
}
