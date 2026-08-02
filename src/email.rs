use lettre::{
    transport::smtp::authentication::Credentials, Message, SmtpTransport, Transport,
};

/// Send a plain-text email over STARTTLS (port 587) via Gmail SMTP.
pub fn send_email(
    subject: &str,
    body: &str,
    to: &str,
    user: &str,
    pass: &str,
) -> Result<(), String> {
    let from_mailbox = user
        .parse()
        .map_err(|e| format!("Invalid from address '{}': {}", user, e))?;
    let to_mailbox = to
        .parse()
        .map_err(|e| format!("Invalid to address '{}': {}", to, e))?;

    let email = Message::builder()
        .from(from_mailbox)
        .to(to_mailbox)
        .subject(subject)
        .body(body.to_owned())
        .map_err(|e| format!("Failed to build email: {}", e))?;

    let creds = Credentials::new(user.to_owned(), pass.to_owned());

    // STARTTLS on port 587 — starttls_relay, NOT relay (which is SMTPS/465).
    let mailer = SmtpTransport::starttls_relay("smtp.gmail.com")
        .map_err(|e| format!("SMTP relay error: {}", e))?
        .credentials(creds)
        .build();

    mailer
        .send(&email)
        .map_err(|e| format!("SMTP send error: {}", e))?;

    Ok(())
}

/// Send a failure notification to the script owner.
pub fn send_failure(msg: &str, user: &str, pass: &str) {
    let body = format!("Script failed with error:\n\n{}", msg);
    if let Err(e) = send_email("market-pulse: Script Failed", &body, user, user, pass) {
        eprintln!("Could not send failure email: {}", e);
    }
}
