use std::env;
use std::fmt;
use std::process::Command;
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    DonorReceipt { donor: String, amount_cents: u64 },
    VolunteerReminder { volunteer: String, shift: String },
    CampaignReport { campaign: String },
}

#[derive(Debug)]
pub enum WorkerError {
    MissingApiKey,
    Transport(String),
    Infrai {
        code: String,
        message: String,
        status: u16,
    },
    InvalidEnvelope,
}

impl fmt::Display for WorkerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingApiKey => write!(f, "INFRAI_API_KEY is required"),
            Self::Transport(message) => write!(f, "transport: {message}"),
            Self::Infrai {
                code,
                message,
                status,
            } => write!(f, "Infrai {status} {code}: {message}"),
            Self::InvalidEnvelope => write!(f, "response was not an Infrai envelope"),
        }
    }
}

pub fn decide(job: &Job) -> &'static str {
    match job {
        Job::DonorReceipt { amount_cents, .. } if *amount_cents > 0 => "send_receipt",
        Job::VolunteerReminder { .. } => "send_reminder",
        Job::CampaignReport { .. } => "build_report",
        Job::DonorReceipt { .. } => "reject",
    }
}

struct InfraiClient {
    key: String,
}

impl InfraiClient {
    fn from_env() -> Result<Self, WorkerError> {
        let key = env::var("INFRAI_API_KEY").map_err(|_| WorkerError::MissingApiKey)?;
        Ok(Self { key })
    }

    fn request(&self, path: &str, body: &str) -> Result<String, WorkerError> {
        let output = Command::new("curl")
            .args(["--silent", "--show-error", "--request", "POST", "--header"])
            .arg(format!("Authorization: Bearer {}", self.key))
            .args([
                "--header",
                "Content-Type: application/json",
                "--data",
                body,
                "--write-out",
                "\n%{http_code}",
                &format!("https://api.infrai.cc{path}"),
            ])
            .output()
            .map_err(|error| WorkerError::Transport(error.to_string()))?;
        if !output.status.success() {
            return Err(WorkerError::Transport(
                String::from_utf8_lossy(&output.stderr).into_owned(),
            ));
        }
        let raw = String::from_utf8_lossy(&output.stdout).into_owned();
        let (envelope, status_text) = raw.rsplit_once('\n').ok_or(WorkerError::InvalidEnvelope)?;
        let status = status_text
            .parse::<u16>()
            .map_err(|_| WorkerError::InvalidEnvelope)?;
        if envelope.contains("\"ok\":true") {
            return Ok(envelope.to_string());
        }
        let code = field(envelope, "code").unwrap_or_else(|| "UNKNOWN".into());
        let message = field(envelope, "message").unwrap_or_else(|| "request rejected".into());
        Err(WorkerError::Infrai {
            code,
            message,
            status,
        })
    }

    fn consume(&self, queue: &str, max_messages: u32) -> Result<String, WorkerError> {
        // queue.consume is the queue boundary used by this worker.
        self.request("/v1/queue/consume", &format!("{{\"queue\":\"{queue}\",\"max_messages\":{max_messages},\"visibility_timeout\":30}}"))
    }

    fn ack(&self, queue: &str, message_id: &str) -> Result<String, WorkerError> {
        self.request(
            "/v1/queue/ack",
            &format!("{{\"queue\":\"{queue}\",\"message_id\":\"{message_id}\"}}"),
        )
    }
}

fn field(body: &str, name: &str) -> Option<String> {
    let marker = format!("\"{name}\":\"");
    let start = body.find(&marker)? + marker.len();
    Some(body[start..].split('"').next()?.to_string())
}

pub fn run(queue: &str, rate_per_second: u32) -> Result<(), WorkerError> {
    let client = InfraiClient::from_env()?;
    let pause = Duration::from_millis(1_000 / u64::from(rate_per_second.max(1)));
    loop {
        let batch = client.consume(queue, 1)?;
        println!("consumed: {batch}");
        if let Some(message_id) = field(&batch, "message_id") {
            client.ack(queue, &message_id)?;
        }
        thread::sleep(pause);
        break;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positive_receipts_are_sent_and_empty_receipts_are_rejected() {
        assert_eq!(
            decide(&Job::DonorReceipt {
                donor: "Ari".into(),
                amount_cents: 2500
            }),
            "send_receipt"
        );
        assert_eq!(
            decide(&Job::DonorReceipt {
                donor: "Ari".into(),
                amount_cents: 0
            }),
            "reject"
        );
    }
}
