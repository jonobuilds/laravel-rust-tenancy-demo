use laravel::db::AnyTransaction;

/// A workspace's invoices, in its own database. The showcases each have an Invoice #42.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("invoices", |table| {
            table.id();
            table.integer("number").unique();
            table.string("client");
            table.big_integer("amount_cents");
            table.string("currency").length(3);
            table.string("status").length(16);
            table.timestamp("receipt_sent_at").nullable();
            table.timestamp("paid_at").nullable();
            // The ApproveInvoice run working on it (unique key `invoice-42`).
            table.string("workflow_run").length(36).nullable();
            table.timestamps();
        })
        .await
}
