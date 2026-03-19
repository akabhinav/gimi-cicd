use gimi_core::{ApprovalConfig, GimiError, Result};
use std::time::Duration;

/// Wait for manual approval.
///
/// In CLI mode, prompts the user via `dialoguer`. If notification channels
/// are configured in the approval config, sends alerts before prompting.
pub async fn wait_for_approval(
    stage_name: &str,
    config: &ApprovalConfig,
    timeout: Duration,
) -> Result<bool> {
    // Send notifications if configured
    for channel in &config.notify {
        let message = channel
            .message
            .as_deref()
            .or(config.message.as_deref())
            .unwrap_or("Pipeline awaiting approval");

        match channel.channel.as_str() {
            "slack" => {
                if let Some(ref webhook_url) = channel.webhook {
                    let notification = gimi_notify::Notification {
                        pipeline: String::new(),
                        stage: stage_name.to_string(),
                        status: "awaiting_approval".to_string(),
                        message: message.to_string(),
                    };
                    if let Err(e) = gimi_notify::slack::send(webhook_url, &notification).await {
                        tracing::warn!("Failed to send Slack notification: {}", e);
                    }
                }
            }
            _ => {
                tracing::debug!(channel = %channel.channel, "Unknown notification channel");
            }
        }
    }

    // CLI approval prompt — run in blocking thread since dialoguer is sync
    let stage = stage_name.to_string();
    let result = tokio::time::timeout(timeout, async {
        tokio::task::spawn_blocking(move || {
            let prompt = format!("Approve stage '{}'?", stage);
            dialoguer::Confirm::new()
                .with_prompt(prompt)
                .default(false)
                .interact()
                .unwrap_or(false)
        })
        .await
        .unwrap_or(false)
    })
    .await;

    match result {
        Ok(approved) => {
            if approved {
                Ok(true)
            } else {
                Err(GimiError::ApprovalDenied {
                    stage: stage_name.to_string(),
                })
            }
        }
        Err(_) => Err(GimiError::ApprovalTimeout {
            stage: stage_name.to_string(),
            timeout: format!("{}s", timeout.as_secs()),
        }),
    }
}
