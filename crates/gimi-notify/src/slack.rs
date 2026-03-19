use crate::{Notification, Result};
use serde_json::json;

/// Send a notification to a Slack incoming webhook.
pub async fn send(webhook_url: &str, notification: &Notification) -> Result<()> {
    let status_emoji = match notification.status.as_str() {
        "passed" => "white_check_mark",
        "failed" => "x",
        "running" => "hourglass_flowing_sand",
        _ => "information_source",
    };

    let payload = json!({
        "text": notification.message,
        "blocks": [
            {
                "type": "section",
                "text": {
                    "type": "mrkdwn",
                    "text": format!(
                        ":{}: *{}* | `{}` → *{}*\n{}",
                        status_emoji,
                        notification.pipeline,
                        notification.stage,
                        notification.status,
                        notification.message
                    )
                }
            }
        ]
    });

    let client = reqwest::Client::new();
    let resp = client
        .post(webhook_url)
        .json(&payload)
        .send()
        .await?;

    if !resp.status().is_success() {
        return Err(crate::NotifyError::Other(format!(
            "Slack webhook returned HTTP {}",
            resp.status()
        )));
    }

    tracing::info!("Slack notification sent");
    Ok(())
}
