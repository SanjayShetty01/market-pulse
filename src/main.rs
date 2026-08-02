mod config;
mod email;
mod fetch;

use chrono::{NaiveTime, Utc};
use std::collections::HashMap;
use std::env;

use config::load_config;
use email::{send_email, send_failure};
use fetch::{get_stock_data, StockResult};

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok(); // loads .env if present, no-op in CI where real env vars are set

    let email_user = env::var("EMAIL_USER").unwrap_or_default();
    let email_pass = env::var("EMAIL_PASS").unwrap_or_default();

    if email_user.is_empty() || email_pass.is_empty() {
        eprintln!("Warning: EMAIL_USER or EMAIL_PASS not set - emails will not be sent.");
    }

    // Market hours guard: NSE 09:15-15:30 IST == 03:45-10:00 UTC
    let now_utc = Utc::now();

    let open_time = NaiveTime::from_hms_opt(3, 45, 0).unwrap();
    let close_time = NaiveTime::from_hms_opt(10, 0, 0).unwrap();

    if now_utc.time() < open_time || now_utc.time() > close_time {
        println!("Market is closed. Skipping.");
        return;
    }

    // Load config
    let config = match load_config("config.yml") {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}", e);
            send_failure(&e, &email_user, &email_pass);
            return;
        }
    };

    // Fetch all quotes
    let mut fetch_errors: Vec<StockResult> = vec![];
    let mut valid: Vec<StockResult> = vec![];

    for stock in config.stocks {
        let ticker = stock.ticker.clone();
        let result = get_stock_data(&ticker).await;
        let sr = StockResult { stock, data: result };
        if sr.data.is_ok() {
            valid.push(sr);
        } else {
            fetch_errors.push(sr);
        }
    }

    // Print status for all valid quotes; collect alerts
    let mut alerts: Vec<StockResult> = vec![];
    for res in &valid {
        let data = res.data.as_ref().unwrap();
        println!(
            "{}: Day Low {:.2}% | Current {:.2}% (threshold: {:.2}%)",
            res.stock.name, data.day_low_pct, data.current_pct, res.stock.threshold
        );
        if data.day_low_pct <= res.stock.threshold {
            alerts.push(res.clone());
        }
    }

    // Print fetch errors to stderr
    for err in &fetch_errors {
        eprintln!(
            "Fetch failed for {}: {}",
            err.stock.name,
            err.data.as_ref().unwrap_err()
        );
    }

    // Send alert emails - one per recipient, grouping all their breaches
    if !alerts.is_empty() {
        if !email_user.is_empty() {
            let mut recipient_map: HashMap<String, Vec<&StockResult>> = HashMap::new();
            for alert in &alerts {
                for email in &alert.stock.alert_emails {
                    recipient_map.entry(email.clone()).or_default().push(alert);
                }
            }

            let date_str = now_utc.format("%Y-%m-%d").to_string();

            for (recipient, items) in &recipient_map {
                let alert_lines: Vec<String> = items
                    .iter()
                    .map(|item| {
                        let data = item.data.as_ref().unwrap();
                        format!(
                            "{}: Day Low breached threshold at {:.2}% \
                             (Day Low: {:.2}, Prev Close: {:.2}, Threshold: {:.2}%)\n\
                             Current Price: {:.2} ({:.2}% from prev close)",
                            item.stock.name,
                            data.day_low_pct,
                            data.day_low,
                            data.prev_close,
                            item.stock.threshold,
                            data.current,
                            data.current_pct
                        )
                    })
                    .collect();

                let body = format!(
                    "The following indices breached their thresholds:\n\n{}",
                    alert_lines.join("\n\n")
                );
                let subject = format!("Stock Alert: Threshold Breached [{}]", date_str);

                match send_email(&subject, &body, recipient, &email_user, &email_pass) {
                    Ok(_) => println!("Alert sent to {}.", recipient),
                    Err(e) => eprintln!("Failed to send alert to {}: {}", recipient, e),
                }
            }
        } else {
            println!("Alerts triggered but email credentials not set - notifications skipped.");
        }
    }

    // Report fetch errors to the owner
    if !fetch_errors.is_empty() {
        let error_lines: Vec<String> = fetch_errors
            .iter()
            .map(|r| format!("{}: {}", r.stock.name, r.data.as_ref().unwrap_err()))
            .collect();
        let msg = format!("Fetch failures:\n\n{}", error_lines.join("\n"));
        if !email_user.is_empty() {
            send_failure(&msg, &email_user, &email_pass);
        } else {
            eprintln!("{}", msg);
        }
    }

    if alerts.is_empty() && fetch_errors.is_empty() {
        println!("No alerts triggered.");
    }
}
