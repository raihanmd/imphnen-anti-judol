//! Submitter orchestration (agent-2): drains the eligible bank into
//! panitia-form-ready batches with pacing + a submission ledger.
//!
//! DESIGN NOTE: the actual HTTP submission to the panitia portal is NOT
//! implemented here — it must be traced first (Burp) once the portal exposes
//! its real form endpoint/CSRF/captcha. Contract: implement
//! `FormDriver::submit_batch()` when the trace lands; everything else (drain,
//! pacing, ledger, idempotency) is already wired.

use rusqlite::Connection;
use std::path::Path;
use std::time::Duration;

pub struct BatchWindow {
    pub size: usize, // 20 per submission per panitia FAQ
    pub gap_ms: u64, // 3 s between submissions
}

impl Default for BatchWindow {
    fn default() -> Self {
        BatchWindow { size: 20, gap_ms: 3000 }
    }
}

/// A drained batch, ready for a FormDriver.
pub struct Batch {
    pub id: String, // uuid-ish: unix_ts-random
    pub entries: Vec<(String, String)>, // (canon, submission_form)
}

/// Pluggable portal adapter. Implement when Burp trace of the real form lands.
pub trait FormDriver {
    /// Submits one batch; returns per-entry statuses aligned with `batch.entries`.
    fn submit_batch(
        &self,
        batch: &Batch,
    ) -> impl std::future::Future<Output = Result<Vec<Result<(), String>>, String>> + Send;
}

/// Drain up to `window.size * batches` eligible entries into paced batches,
/// calling `driver.submit_batch` for each. Marks `submitted=1` on successes.
pub async fn drain<D: FormDriver>(
    db_path: &Path,
    driver: &D,
    window: BatchWindow,
    max_batches: usize,
) -> Result<(usize, usize), String> {
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    let rows: Vec<(String, String)> = crate::export::eligible_submission_forms(&conn)
        .into_iter()
        .take(window.size * max_batches)
        .collect();

    let mut total_ok = 0;
    let mut total_fail = 0;
    for chunk in rows.chunks(window.size) {
        let batch = Batch {
            id: format!("b-{}", chrono_like_now()),
            entries: chunk.to_vec(),
        };
        match driver.submit_batch(&batch).await {
            Ok(per_entry) => {
                for ((canon, _), res) in batch.entries.iter().zip(per_entry) {
                    match res {
                        Ok(()) => {
                            total_ok += 1;
                            let _ = conn.execute(
                                "UPDATE entries SET submitted=1, exported=1 WHERE canon=?1",
                                [canon],
                            );
                        }
                        Err(reason) => {
                            total_fail += 1;
                            eprintln!("!submit fail [{canon}]: {reason}");
                        }
                    }
                }
            }
            Err(batch_err) => {
                total_fail += batch.entries.len();
                eprintln!("!batch {} failed: {batch_err}", batch.id);
            }
        }
        tokio::time::sleep(Duration::from_millis(window.gap_ms)).await;
    }
    Ok((total_ok, total_fail))
}

fn chrono_like_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
