use std::time::Duration;

/// Parse a delay string (e.g., "5s", "1m") into a Duration.
pub fn parse_delay(delay: &str) -> Duration {
    let s = delay.trim();
    if let Some(minutes) = s.strip_suffix('m') {
        Duration::from_secs(minutes.parse::<u64>().unwrap_or(1) * 60)
    } else if let Some(seconds) = s.strip_suffix('s') {
        Duration::from_secs(seconds.parse::<u64>().unwrap_or(5))
    } else {
        Duration::from_secs(s.parse::<u64>().unwrap_or(5))
    }
}

/// Execute a future with retry logic.
///
/// Retries `count` times with the specified `delay` between attempts.
/// Returns the first successful result, or the last error.
pub async fn with_retry<F, Fut, T, E>(count: u32, delay: &str, mut f: F) -> std::result::Result<T, E>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = std::result::Result<T, E>>,
    E: std::fmt::Display,
{
    let delay_duration = parse_delay(delay);
    let mut last_err = None;

    for attempt in 0..=count {
        match f().await {
            Ok(result) => return Ok(result),
            Err(e) => {
                if attempt < count {
                    tracing::warn!(
                        attempt = attempt + 1,
                        max_attempts = count + 1,
                        delay = ?delay_duration,
                        "Step failed ({}), retrying...", e
                    );
                    tokio::time::sleep(delay_duration).await;
                }
                last_err = Some(e);
            }
        }
    }

    Err(last_err.unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_delay_seconds() {
        assert_eq!(parse_delay("5s"), Duration::from_secs(5));
    }

    #[test]
    fn parse_delay_minutes() {
        assert_eq!(parse_delay("2m"), Duration::from_secs(120));
    }

    #[tokio::test]
    async fn retry_succeeds_first_try() {
        let result: std::result::Result<i32, String> =
            with_retry(3, "0s", || async { Ok(42) }).await;
        assert_eq!(result.unwrap(), 42);
    }
}
