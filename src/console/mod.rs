mod inspire;

use laravel::schedule::{self, Schedule};

/// Hourly tasks only, plus one nightly job, so nothing wakes the app or the serverless database
/// more often than that.
#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    // Visitor workspaces past their 24 hours: database, login roles, workflow runs, row.
    schedule
        .command("tenants:delete-due")
        .name("delete workspaces past their 24 hours")
        .hourly()
        .on_one_runner();
    // Keep three pending databases ready, so "Create a workspace" is a rename.
    schedule
        .command("tenants:pending-create --fill")
        .name("refill the pending pool")
        .hourly()
        .on_one_runner();
    // Anything a delayed job or workflow left on the queue (the demo has no standing worker).
    schedule
        .command("queue:work --stop-when-empty --max-time=600")
        .name("drain the queue")
        .hourly()
        .on_one_runner();
    // Midnight UTC: reset the showcases and their Invoice #42 runs, then the rolling migration.
    schedule
        .command("demo:nightly")
        .name("nightly showcase reset and rolling migration")
        .daily_at("00:00")
        .on_one_runner();
}
