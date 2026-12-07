//! California data breach notices (Cal. Civ. Code §1798.82) for Laravel for Rust: register a
//! breach of the security of the system, assess whether residents must be told, notify them "in
//! the most expedient time possible" by a target you set (California fixes no number of days),
//! hold the notice while law enforcement asks (§1798.82(c)), send the Attorney General a sample
//! above 500 residents (§1798.82(f)), build the notice in the statutory format (§1798.82(d)(1)) and
//! list what's overdue (`ccpa:breaches-overdue`).

use laravel::config::{Config, Env};
use laravel::console::clap;
use laravel::container::Registrar;
use laravel::db::{self, Json, col};
use laravel::foundation::ServiceProvider;
use laravel::model::{create, model, update};
use laravel::time::{Timestamp, ToSpan, tz::TimeZone};
use serde_json::Value;

/// A breach of the security of the system (§1798.82(g)).
#[model(table = "ccpa_breaches")]
pub struct Breach {
    pub id: i64,
    pub title: String,
    pub what_happened: Option<String>,
    pub occurred_at: Option<Timestamp>,
    pub discovered_at: Timestamp,
    /// Your own target; `None` when `CCPA_BREACHES_TARGET_DAYS` is off.
    pub due_at: Option<Timestamp>,
    /// What information was involved (§1798.82(h)), a JSON list of strings.
    pub data_categories: Option<Json<Value>>,
    /// California residents.
    pub affected_residents: Option<i64>,
    pub encrypted: bool,
    /// `None` = not assessed yet.
    pub notification_required: Option<bool>,
    pub assessment: Option<String>,
    pub what_we_are_doing: Option<String>,
    pub what_you_can_do: Option<String>,
    pub law_enforcement_delay: Option<String>,
    pub residents_notified_at: Option<Timestamp>,
    pub substitute_notice: bool,
    pub attorney_general_notified_at: Option<Timestamp>,
    pub attorney_general_reference: Option<String>,
    pub closed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Breach {
    /// Not assessed yet, or notification required and residents not told.
    #[must_use]
    pub fn owes_resident_notice(&self) -> bool {
        self.closed_at.is_none()
            && self.notification_required != Some(false)
            && self.residents_notified_at.is_none()
    }

    /// More than `attorney_general_threshold` residents to notify: submit a sample copy to the
    /// Attorney General (§1798.82(f)).
    #[must_use]
    pub fn owes_attorney_general_notice(&self) -> bool {
        self.closed_at.is_none()
            && self.notification_required == Some(true)
            && self.affected_residents.unwrap_or(0) > config().attorney_general_threshold
            && self.attorney_general_notified_at.is_none()
    }

    /// Past your target and not delayed at the request of law enforcement (§1798.82(c)).
    #[must_use]
    pub fn is_overdue(&self) -> bool {
        self.owes_resident_notice()
            && self.law_enforcement_delay.is_none()
            && self.due_at.is_some_and(|at| at < Timestamp::now())
    }

    /// The categories involved.
    #[must_use]
    pub fn categories(&self) -> Vec<String> {
        self.data_categories
            .as_ref()
            .and_then(|json| json.0.as_array())
            .map(|list| {
                list.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// Optional details of a new breach.
#[derive(Debug, Clone, Default)]
pub struct Details {
    pub what_happened: Option<String>,
    pub occurred_at: Option<Timestamp>,
    pub data_categories: Option<Vec<String>>,
    pub affected_residents: Option<i64>,
    pub encrypted: bool,
    pub what_we_are_doing: Option<String>,
    pub what_you_can_do: Option<String>,
}

/// Package config.
#[derive(Debug, Clone)]
pub struct BreachesConfig {
    /// `CCPA_BREACHES_TARGET_DAYS`, default 30; empty turns the overdue alerts off.
    pub target_days: Option<i64>,
    /// `CCPA_BREACHES_ATTORNEY_GENERAL_THRESHOLD`, default 500.
    pub attorney_general_threshold: i64,
}

fn config() -> BreachesConfig {
    laravel::config::config()
        .section::<BreachesConfig>()
        .clone()
}

/// Register a breach, `discovered_at` defaulting to now; the target date counts from it.
///
/// # Errors
///
/// When the insert fails.
pub async fn open(
    title: &str,
    discovered_at: Option<Timestamp>,
    details: Details,
) -> laravel::Result<Breach> {
    let discovered_at = discovered_at.unwrap_or_else(Timestamp::now);
    let due_at = match config().target_days {
        Some(days) => Some(
            discovered_at
                .to_zoned_datetime(TimeZone::UTC)
                .checked_add(days.days())?
                .timestamp(),
        ),
        None => None,
    };
    create!(Breach {
        title: title,
        what_happened: details.what_happened,
        occurred_at: details.occurred_at,
        discovered_at,
        due_at,
        data_categories: details.data_categories.map(|c| Json(Value::from(c))),
        affected_residents: details.affected_residents,
        encrypted: details.encrypted,
        notification_required: None::<bool>,
        assessment: None::<String>,
        what_we_are_doing: details.what_we_are_doing,
        what_you_can_do: details.what_you_can_do,
        law_enforcement_delay: None::<String>,
        residents_notified_at: None::<Timestamp>,
        substitute_notice: false,
        attorney_general_notified_at: None::<Timestamp>,
        attorney_general_reference: None::<String>,
        closed_at: None::<Timestamp>,
    })
    .await
}

/// Record whether residents must be told: unencrypted personal information as defined in
/// §1798.82(h), or encrypted data with its key, was (reasonably believed to be) acquired by an
/// unauthorized person. Keep the reasoning in `assessment`.
///
/// # Errors
///
/// When the update fails.
pub async fn assess(
    breach: &mut Breach,
    notification_required: bool,
    assessment: Option<&str>,
) -> laravel::Result<()> {
    let assessment = assessment
        .map(str::to_owned)
        .or_else(|| breach.assessment.clone());
    update!(breach {
        notification_required: Some(notification_required),
        assessment
    })
    .await
}

/// Law enforcement determined that notifying would impede a criminal investigation
/// (§1798.82(c)): no overdue alert until residents are told.
///
/// # Errors
///
/// When the update fails.
pub async fn delay_for_law_enforcement(breach: &mut Breach, reason: &str) -> laravel::Result<()> {
    update!(breach {
        law_enforcement_delay: Some(reason.to_owned())
    })
    .await
}

/// Residents were told; `substitute` for a substitute notice (email, website, statewide media)
/// where §1798.82(j) allows it.
///
/// # Errors
///
/// When the update fails.
pub async fn notify_residents(
    breach: &mut Breach,
    at: Option<Timestamp>,
    substitute: bool,
) -> laravel::Result<()> {
    update!(breach {
        residents_notified_at: Some(at.unwrap_or_else(Timestamp::now)),
        substitute_notice: substitute,
    })
    .await
}

/// A sample copy of the notice was submitted to the Attorney General (§1798.82(f)).
///
/// # Errors
///
/// When the update fails.
pub async fn notify_attorney_general(
    breach: &mut Breach,
    reference: Option<&str>,
    at: Option<Timestamp>,
) -> laravel::Result<()> {
    update!(breach {
        attorney_general_notified_at: Some(at.unwrap_or_else(Timestamp::now)),
        attorney_general_reference: reference.map(str::to_owned),
    })
    .await
}

/// # Errors
///
/// When not assessed, a notice is still owed, or the update fails.
pub async fn close(breach: &mut Breach) -> laravel::Result<()> {
    if breach.notification_required.is_none() {
        return Err(laravel::Error::msg(format!(
            "Assess breach [{}] before closing it.",
            breach.id
        )));
    }
    if breach.owes_resident_notice() || breach.owes_attorney_general_notice() {
        return Err(laravel::Error::msg(format!(
            "Breach [{}] still owes a notice.",
            breach.id
        )));
    }
    update!(breach {
        closed_at: Some(Timestamp::now())
    })
    .await
}

/// The notice in the format of §1798.82(d)(1): the title "Notice of Data Breach", then these
/// headings in this order, each with its text.
#[must_use]
pub fn notice(breach: &Breach, contact: &str) -> Vec<(&'static str, Option<String>)> {
    vec![
        ("title", Some("Notice of Data Breach".to_owned())),
        ("What Happened?", breach.what_happened.clone()),
        (
            "What Information Was Involved?",
            Some(breach.categories().join(", ")),
        ),
        ("What We Are Doing.", breach.what_we_are_doing.clone()),
        ("What You Can Do.", breach.what_you_can_do.clone()),
        ("For More Information.", Some(contact.to_owned())),
    ]
}

fn may_owe_residents() -> db::Condition {
    db::any([
        col("notification_required").is_null(),
        col("notification_required").eq(true),
    ])
}

/// Open breaches still owing the residents' or the Attorney General's notice.
///
/// # Errors
///
/// When the query fails.
pub async fn pending() -> laravel::Result<Vec<Breach>> {
    let residents = col("residents_notified_at").is_null() & may_owe_residents();
    let attorney_general = col("notification_required").eq(true)
        & col("affected_residents").gt(config().attorney_general_threshold)
        & col("attorney_general_notified_at").is_null();
    Breach::query()
        .filter(col("closed_at").is_null() & db::any([residents, attorney_general]))
        .order_by(Breach::id.asc())
        .get()
        .await
}

/// Breaches whose residents weren't told by your target, without a law enforcement delay.
///
/// # Errors
///
/// When the query fails.
pub async fn overdue() -> laravel::Result<Vec<Breach>> {
    Breach::query()
        .filter(
            col("closed_at").is_null()
                & col("residents_notified_at").is_null()
                & col("law_enforcement_delay").is_null()
                & may_owe_residents()
                & col("due_at").is_not_null()
                & Breach::due_at.lt(Timestamp::now()),
        )
        .order_by(Breach::id.asc())
        .get()
        .await
}

/// `ccpa:breaches-overdue`.
#[derive(clap::Parser)]
#[command(
    name = "ccpa:breaches-overdue",
    about = "List breaches whose residents were not notified by your target date"
)]
pub struct OverdueCommand;

#[laravel::console::command]
impl OverdueCommand {
    async fn handle(self) -> laravel::Result<()> {
        let breaches = overdue().await?;
        if breaches.is_empty() {
            println!("No overdue breaches.");
            return Ok(());
        }
        for breach in &breaches {
            println!("#{} {}", breach.id, breach.title);
        }
        println!(
            "{} breach(es) past your notification target.",
            breaches.len()
        );
        Ok(())
    }
}

/// Registers the `ccpa_breaches` migration and `ccpa:breaches-overdue`.
pub struct CcpaBreachesServiceProvider;

impl ServiceProvider for CcpaBreachesServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let target_days = match env.get::<String>("CCPA_BREACHES_TARGET_DAYS") {
            Some(text) => text.trim().parse().ok(),
            None => Some(30),
        };
        config.set(BreachesConfig {
            target_days,
            attorney_general_threshold: env
                .get("CCPA_BREACHES_ATTORNEY_GENERAL_THRESHOLD")
                .unwrap_or(500),
        });
    }

    fn register(&self, app: &mut Registrar) {
        app.migrations().add(migrations());
        app.commands().add::<OverdueCommand>();
    }
}

laravel::db::migrations!(fn migrations = "database/migrations");
