use laravel::config::Env;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel_rust_ccpa_breaches::{
    CcpaBreachesServiceProvider, Details, assess, close, delay_for_law_enforcement, notice,
    notify_attorney_general, notify_residents, open, overdue, pending,
};

fn app() -> Application {
    Application::configure()
        .replace_env(Env::from_iter([
            ("APP_ENV", "testing"),
            (
                "APP_KEY",
                "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
            ),
            ("DB_CONNECTION", "primary"),
            ("DATABASE_URL", "sqlite::memory:"),
        ]))
        .with_providers(|providers| {
            providers.add(CcpaBreachesServiceProvider);
        })
        .refresh_database()
        .create()
}

fn at(value: &str) -> Timestamp {
    value.parse().unwrap()
}

#[tokio::test]
async fn target_date_law_enforcement_delay_and_attorney_general_sample() {
    app()
        .scope(async || {
            let details = Details {
                what_happened: Some("A laptop was stolen.".into()),
                data_categories: Some(vec!["name".into(), "Social Security number".into()]),
                affected_residents: Some(800),
                what_we_are_doing: Some("Remote wipe.".into()),
                what_you_can_do: Some("Freeze your credit.".into()),
                ..Details::default()
            };
            let mut breach =
                open("Stolen laptop", Some(at("2026-01-05T10:00:00Z")), details).await?;
            assert_eq!(breach.due_at, Some(at("2026-02-04T10:00:00Z")), "30 days");
            assert!(breach.is_overdue());
            assert_eq!(overdue().await?.len(), 1);
            assert!(close(&mut breach).await.is_err(), "not assessed");

            delay_for_law_enforcement(&mut breach, "Police investigation").await?;
            assert!(overdue().await?.is_empty(), "delayed by law enforcement");

            assess(&mut breach, true, Some("Unencrypted SSNs")).await?;
            notify_residents(&mut breach, None, false).await?;
            assert!(breach.owes_attorney_general_notice(), "more than 500");
            assert_eq!(pending().await?.len(), 1);
            assert!(close(&mut breach).await.is_err(), "owes the AG sample");
            notify_attorney_general(&mut breach, Some("AG-1"), None).await?;
            assert!(pending().await?.is_empty());
            close(&mut breach).await?;

            let text = notice(&breach, "privacy@example.com");
            assert_eq!(text[0].1.as_deref(), Some("Notice of Data Breach"));
            assert_eq!(text[2].0, "What Information Was Involved?");
            assert_eq!(text[2].1.as_deref(), Some("name, Social Security number"));
            assert_eq!(text[5].1.as_deref(), Some("privacy@example.com"));

            let mut minor = open("Encrypted backup lost", None, Details::default()).await?;
            assert_eq!(pending().await?.len(), 1, "not assessed yet");
            assess(&mut minor, false, Some("Encrypted, key safe")).await?;
            assert!(!minor.owes_resident_notice());
            assert!(pending().await?.is_empty());
            close(&mut minor).await?;
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
