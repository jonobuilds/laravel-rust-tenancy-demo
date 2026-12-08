//! Invoice #42: the same workflow, under the same unique key (`invoice-42`), in both showcases,
//! two separate runs. Submitted → manager approval (waits for a resume) → send receipt (a
//! queued job) → mark paid.

use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;
use laravel::workflow::{self, Run, Started, Status, workflow};
use laravel_rust_tenancy::jobs::{JobTenant, TenantAware};
use laravel_rust_tenancy::tenancy;
use laravel_rust_tenancy::workflows::as_tenant;
use serde::Serialize;

use super::DemoConfig;
use crate::tenancy::Teams;

/// The invoice number both showcases have.
pub const NUMBER: i64 = 42;
/// The run's unique key. The package keeps each workspace's apart.
pub const UNIQUE_KEY: &str = "invoice-42";
/// What the manager's approval resumes.
pub const APPROVAL_TOKEN: &str = "invoice-42.approval";

/// The step names, in order, as the page lists them.
pub const STEPS: [&str; 4] = ["submitted", "manager approval", "send receipt", "mark paid"];

#[derive(Queueable)]
pub struct ApproveInvoice {
    pub tenant: JobTenant,
    pub invoice: i64,
}

#[workflow(name = "invoices.approve")]
impl ApproveInvoice {
    async fn handle(self, run: &Run) -> laravel::Result<()> {
        let invoice = self.invoice;
        run.step(
            "submitted",
            as_tenant(
                &self.tenant,
                &Teams,
                async move { set_status(invoice, "submitted").await },
            ),
        )
        .await?;

        let approved = run.wait_for::<bool>(APPROVAL_TOKEN).await?;
        if !approved {
            return Ok(());
        }

        let tenant = self.tenant.clone();
        run.step(
            "send receipt",
            as_tenant(&self.tenant, &Teams, async move {
                set_status(invoice, "approved").await?;
                SendReceipt { tenant, invoice }.dispatch().await?;
                Ok(())
            }),
        )
        .await?;

        run.step(
            "mark paid",
            as_tenant(&self.tenant, &Teams, async move {
                let now = laravel::now().timestamp();
                laravel::db::default_connection()?
                    .query("UPDATE invoices SET status = 'paid', paid_at = $1, updated_at = $1 WHERE id = $2")
                    .bind(now)
                    .bind(invoice)
                    .update()
                    .await?;
                Ok(())
            }),
        )
        .await?;
        Ok(())
    }
}

async fn set_status(invoice: i64, status: &str) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    laravel::db::default_connection()?
        .query("UPDATE invoices SET status = $1, updated_at = $2 WHERE id = $3")
        .bind(status)
        .bind(now)
        .bind(invoice)
        .update()
        .await?;
    Ok(())
}

/// The receipt, as a queued job in the workspace. The demo's mailer is the log mailer, so the
/// receipt is a log line; the job records when it ran.
#[derive(Queueable)]
pub struct SendReceipt {
    pub tenant: JobTenant,
    pub invoice: i64,
}

#[job(name = "invoices.send_receipt", tries = 3)]
impl SendReceipt {
    fn middleware(&self) -> TenantAware<Teams> {
        TenantAware::new(&self.tenant, Teams)
    }

    async fn handle(self) -> laravel::Result<()> {
        let key = tenancy::require_key()?;
        let now = laravel::now().timestamp();
        laravel::db::default_connection()?
            .query("UPDATE invoices SET receipt_sent_at = $1, updated_at = $1 WHERE id = $2")
            .bind(now)
            .bind(self.invoice)
            .update()
            .await?;
        tracing::info!(workspace = %key, invoice = NUMBER, "receipt sent (log mailer only)");
        Ok(())
    }
}

/// Seed Invoice #42 in the current workspace (or reset it) and start its run. Inside the
/// workspace's scope, outside any transaction.
pub async fn seed_and_start(client: &str, amount_cents: i64, currency: &str) -> laravel::Result<()> {
    let connection = laravel::db::default_connection()?;
    // A run left from yesterday is cancelled, which frees the unique key.
    if let Some(run) = connection
        .query("SELECT workflow_run FROM invoices WHERE number = $1")
        .bind(NUMBER)
        .scalar::<Option<String>>()
        .await?
        .flatten()
        && let Ok(id) = run.parse()
        && let Some(info) = workflow::find(id).await?
        && matches!(info.status(), Status::Pending | Status::Running | Status::Waiting)
    {
        workflow::cancel(id).await?;
    }
    let now = laravel::now().timestamp();
    connection
        .query("DELETE FROM invoices WHERE number = $1")
        .bind(NUMBER)
        .delete()
        .await?;
    let id: i64 = connection
        .query(
            "INSERT INTO invoices (number, client, amount_cents, currency, status, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, 'draft', $5, $5) RETURNING id",
        )
        .bind(NUMBER)
        .bind(client)
        .bind(amount_cents)
        .bind(currency)
        .bind(now)
        .scalar::<i64>()
        .await?
        .ok_or_else(|| laravel::Error::msg("no invoice id"))?;
    let started = ApproveInvoice {
        tenant: JobTenant::require()?,
        invoice: id,
    }
    .start()
    .unique(UNIQUE_KEY)
    .await?;
    let run_id = match started {
        Started::New(id) | Started::Existing(id) | Started::Pending(id) => id,
        _ => started.id(),
    };
    connection
        .query("UPDATE invoices SET workflow_run = $1 WHERE id = $2")
        .bind(run_id.to_string())
        .bind(id)
        .update()
        .await?;
    Ok(())
}

fn status_name(status: Status) -> &'static str {
    match status {
        Status::Pending => "pending",
        Status::Running => "running",
        Status::Waiting => "waiting",
        Status::Completed => "completed",
        Status::Failed => "failed",
        Status::Cancelled => "cancelled",
        _ => "unknown",
    }
}

/// One showcase's Invoice #42 and its run, as the page shows it.
#[derive(Debug, Clone, Serialize)]
pub struct InvoiceView {
    pub workspace: String,
    pub workspace_name: String,
    pub database: String,
    pub client: String,
    pub amount: String,
    pub status: String,
    pub receipt_sent_at: Option<Timestamp>,
    pub paid_at: Option<Timestamp>,
    pub workflow: String,
    pub unique_key: String,
    pub run_id: Option<String>,
    pub run_status: String,
    pub current_step: String,
    pub steps_done: Vec<String>,
    pub waiting_for: Option<String>,
    pub resume_host: String,
}

/// Read a showcase's invoice and run from the central side, inside that showcase's scope
/// (`workflows::as_tenant`), so the run is looked up in its own segment.
pub async fn read(key: &str) -> laravel::Result<Option<InvoiceView>> {
    let tenant: JobTenant = serde_json::from_value(serde_json::Value::String(key.to_owned()))
        .map_err(|error| laravel::Error::msg(error.to_string()))?;
    let workspace = key.to_owned();
    // Boxed: the nested scopes make a large future, which overflows a worker's stack in
    // debug builds when it sits inline.
    Box::pin(tenancy::central(Box::pin(async move {
        as_tenant(&tenant, &Teams, Box::pin(async move { read_here(&workspace).await })).await
    })))
    .await
}

async fn read_here(key: &str) -> laravel::Result<Option<InvoiceView>> {
    let connection = laravel::db::default_connection()?;
    let database: String = connection
        .query("SELECT current_database()::text")
        .scalar::<String>()
        .await?
        .unwrap_or_default();
    let Some(row) = connection
        .query(
            "SELECT client, amount_cents, currency, status, receipt_sent_at, paid_at, workflow_run \
             FROM invoices WHERE number = $1",
        )
        .bind(NUMBER)
        .select_one()
        .await?
    else {
        return Ok(None);
    };
    let run_id: Option<String> = row.try_get("workflow_run")?;
    let info = match run_id.as_deref().and_then(|id| id.parse().ok()) {
        Some(id) => workflow::find(id).await?,
        None => None,
    };
    let (run_status, steps_done, waiting_for) = match &info {
        Some(info) => (
            status_name(info.status()).to_owned(),
            info.steps()
                .iter()
                .filter(|step| step.finished_at().is_some() && step.error().is_none())
                .map(|step| step.name().to_owned())
                .collect::<Vec<_>>(),
            info.waiting_for().next().map(str::to_owned),
        ),
        None => ("no run".to_owned(), Vec::new(), None),
    };
    let current_step = if waiting_for.is_some() {
        "manager approval".to_owned()
    } else if run_status == "completed" {
        "done".to_owned()
    } else {
        STEPS
            .iter()
            .find(|step| **step != "manager approval" && !steps_done.iter().any(|done| done == *step))
            .map_or_else(|| run_status.clone(), |step| (*step).to_owned())
    };
    let amount_cents: i64 = row.try_get("amount_cents")?;
    let currency: String = row.try_get("currency")?;
    Ok(Some(InvoiceView {
        workspace: key.to_owned(),
        workspace_name: super::showcase_name(key).unwrap_or(key).to_owned(),
        database,
        client: row.try_get("client")?,
        amount: format!("{currency} {}.{:02}", amount_cents / 100, amount_cents % 100),
        status: row.try_get("status")?,
        receipt_sent_at: row.try_get("receipt_sent_at")?,
        paid_at: row.try_get("paid_at")?,
        workflow: "invoices.approve".to_owned(),
        unique_key: UNIQUE_KEY.to_owned(),
        run_id,
        run_status,
        current_step,
        steps_done,
        waiting_for,
        resume_host: DemoConfig::current().workspace_host(key),
    }))
}
