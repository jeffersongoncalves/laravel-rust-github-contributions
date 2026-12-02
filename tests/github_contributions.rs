use laravel::Application;
use laravel::config::Env;
use laravel::http::client;
use laravel_rust_github_contributions::{
    Calendar, GitHubContributions, GitHubContributionsConfig, level,
};
use serde_json::json;

fn calendar_body() -> serde_json::Value {
    json!({ "data": { "user": { "contributionsCollection": { "contributionCalendar": {
        "totalContributions": 12,
        "weeks": [
            { "contributionDays": [
                { "weekday": 5, "contributionLevel": "FIRST_QUARTILE" },
                { "weekday": 6, "contributionLevel": "FOURTH_QUARTILE" }
            ] },
            { "contributionDays": [
                { "weekday": 0, "contributionLevel": "SECOND_QUARTILE" }
            ] }
        ]
    } } } } })
}

#[test]
fn levels() {
    assert_eq!(level("THIRD_QUARTILE"), 3);
    assert_eq!(level("NONE"), 0);
}

#[tokio::test]
async fn fetches_maps_and_caches() {
    Application::configure()
        .replace_env(Env::default())
        .create()
        .scope(async || {
            let http = client::fake().with("https://api.github.com/graphql", calendar_body());
            let gh = GitHubContributions::new(GitHubContributionsConfig {
                token: Some("tok".into()),
                ..GitHubContributionsConfig::default()
            });

            let calendar = gh.fetch("octocat").await;
            assert_eq!(calendar.total, 12);
            assert_eq!(calendar.cells, [0, 0, 0, 0, 0, 1, 4, 2, 0, 0, 0, 0, 0, 0]);
            gh.fetch("octocat").await;

            assert_eq!(http.sent().len(), 1, "second call served from cache");
            assert_eq!(http.sent()[0].header("authorization"), Some("Bearer tok"));
        })
        .await;
}

#[tokio::test]
async fn failures_are_empty_and_not_cached() {
    Application::configure()
        .replace_env(Env::default())
        .create()
        .scope(async || {
            let http = client::fake().with(
                "https://api.github.com/graphql",
                json!({ "errors": [{ "type": "RATE_LIMITED" }] }),
            );
            let gh = GitHubContributions::new(GitHubContributionsConfig {
                token: Some("tok".into()),
                ..GitHubContributionsConfig::default()
            });
            assert_eq!(gh.fetch("octocat").await, Calendar::default());
            assert_eq!(gh.fetch("octocat").await, Calendar::default());
            assert_eq!(http.sent().len(), 2);

            assert_eq!(
                GitHubContributions::default().fetch("x").await,
                Calendar::default()
            );
        })
        .await;
}
