//! The isolation lab's seven attempts, run for real from both showcases against a throwaway
//! PostgreSQL. `scripts/test-isolation-lab.sh` sets that server up, starts the demo for the
//! session-cookie attempt, runs these tests and removes everything. Without it (no `LAB_TEST`),
//! they skip.

use app::demo::lab::{self, Sides};
use app::tenancy::Team;
use laravel::testing::prelude::*;
use laravel_rust_tenancy::tenancy;

/// The demo as configured by the script's environment, with no test database of its own: the
/// lab needs the real central database, the showcases' databases and their login roles.
fn lab_app() -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("APP_ENV", "testing"), ("OTEL_SDK_DISABLED", "true")])
        .create()
}

fn enabled() -> bool {
    let on = std::env::var("LAB_TEST").is_ok_and(|value| value == "1");
    if !on {
        eprintln!("skipped: run scripts/test-isolation-lab.sh for the isolation lab tests");
    }
    on
}

async fn run_all_from(source: &'static str) -> laravel::Result<Vec<lab::Outcome>> {
    let team = Team::query()
        .filter(Team::slug.eq(source))
        .first()
        .await?
        .unwrap_or_else(|| panic!("showcase `{source}` is missing: did demo:setup run?"));
    tenancy::run(&team, async move {
        let sides = Sides::for_source(source)?;
        let mut outcomes = Vec::new();
        for id in 1..=7 {
            outcomes.push(lab::run(id, &sides).await?);
        }
        Ok::<_, laravel::Error>(outcomes)
    })
    .await?
}

fn expect(outcomes: &[lab::Outcome], id: u8, needle: &str) {
    let outcome = &outcomes[usize::from(id - 1)];
    assert!(
        outcome.response.contains(needle),
        "attempt {id}: expected the response to mention {needle:?}, got:\n{}",
        outcome.response
    );
}

#[laravel::test(app = lab_app)]
async fn every_attempt_is_blocked_from_both_showcases(_app: Application) -> laravel::Result<()> {
    if !enabled() {
        return Ok(());
    }
    for (source, target) in [("acme", "globex"), ("globex", "acme")] {
        let outcomes = run_all_from(source).await?;
        assert_eq!(outcomes.len(), 7);
        for outcome in &outcomes {
            assert!(
                outcome.blocked,
                "attempt {} from {source} got through:\n{}\n{}",
                outcome.id, outcome.statement, outcome.response
            );
        }
        // The server's own refusals, not an error of the lab's.
        expect(
            &outcomes,
            1,
            &format!("permission denied for database \"tenant_{target}\""),
        );
        expect(&outcomes, 2, "permission denied for database \"demo_central\"");
        expect(&outcomes, 3, "permission denied to create database");
        expect(&outcomes, 4, "permission denied to create role");
        expect(&outcomes, 4, "permission denied to grant role");
        expect(&outcomes, 5, "permission denied to terminate process");
        // Refused by the session binding, not by CSRF: a CSRF 403 would be "not tested".
        expect(&outcomes, 6, "HTTP 403 (no X-CSRF-Error header");
        expect(&outcomes, 7, &format!("value written by {source}"));

        // The cookie attempt's throwaway user is gone again.
        let team = Team::query()
            .filter(Team::slug.eq(source))
            .first()
            .await?
            .expect("showcase");
        let left = tenancy::run(&team, async {
            laravel::db::default_connection()?
                .query("SELECT count(*) FROM users WHERE email LIKE '%@lab.invalid'")
                .scalar::<i64>()
                .await
        })
        .await??;
        assert_eq!(left.unwrap_or_default(), 0, "the lab left a throwaway user in {source}");
    }
    Ok(())
}
