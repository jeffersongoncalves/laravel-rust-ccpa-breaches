use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("ccpa_breaches", |table| {
            table.id();
            table.string("title");
            table.text("what_happened").nullable();
            table.timestamp("occurred_at").nullable();
            table.timestamp("discovered_at");
            table.timestamp("due_at").nullable().index();
            table.json("data_categories").nullable();
            table.big_integer("affected_residents").nullable();
            table.boolean("encrypted").default(false);
            table.boolean("notification_required").nullable();
            table.text("assessment").nullable();
            table.text("what_we_are_doing").nullable();
            table.text("what_you_can_do").nullable();
            table.text("law_enforcement_delay").nullable();
            table.timestamp("residents_notified_at").nullable();
            table.boolean("substitute_notice").default(false);
            table.timestamp("attorney_general_notified_at").nullable();
            table.string("attorney_general_reference").nullable();
            table.timestamp("closed_at").nullable();
            table.timestamp("created_at");
            table.timestamp("updated_at");
        })
        .await
}
