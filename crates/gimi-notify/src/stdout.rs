use crate::Notification;
use colored::Colorize;

/// Print a notification to the terminal with color coding.
pub fn print(notification: &Notification) {
    let status_colored = match notification.status.as_str() {
        "passed" => notification.status.green().bold(),
        "failed" => notification.status.red().bold(),
        "running" => notification.status.blue().bold(),
        "skipped" => notification.status.yellow().bold(),
        _ => notification.status.normal(),
    };

    println!(
        "{} {} [{}] {}",
        "▸".bold(),
        notification.pipeline.bold(),
        status_colored,
        notification.message
    );
}
