use crate::{Notification, Result};

/// Send a notification as a JSON POST to an arbitrary webhook URL.
pub async fn send(url: &str, notification: &Notification) -> Result<()> {
    let client = reqwest::Client::new();
    let resp = client.post(url).json(notification).send().await?;

    if !resp.status().is_success() {
        return Err(crate::NotifyError::Other(format!(
            "Webhook returned HTTP {}",
            resp.status()
        )));
    }

    tracing::info!(url = url, "Webhook notification sent");
    Ok(())
}
