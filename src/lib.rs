//! GitHub contribution calendar for Laravel for Rust: one GraphQL call mapped to a flat,
//! column-major list of levels (0-4) ready for a heatmap, cached per login. Failures return an
//! empty calendar (never an error) and are never cached.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::PendingRequest;
use serde_json::{Value, json};

const QUERY: &str = "query($login: String!) { user(login: $login) { contributionsCollection { contributionCalendar { totalContributions weeks { contributionDays { contributionCount contributionLevel weekday } } } } } }";

/// Package config, read from env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHubContributionsConfig {
    /// `GITHUB_TOKEN` (required by GitHub's GraphQL API).
    pub token: Option<String>,
    /// `GITHUB_CONTRIBUTIONS_USER_AGENT`, default `laravel-github-contributions`.
    pub user_agent: String,
    /// `GITHUB_CONTRIBUTIONS_CACHE_TTL` (seconds), default 3600, 0 = off.
    pub cache_ttl: Duration,
}

impl Default for GitHubContributionsConfig {
    fn default() -> Self {
        Self {
            token: None,
            user_agent: "laravel-github-contributions".into(),
            cache_ttl: Duration::from_secs(3600),
        }
    }
}

/// A contribution calendar: levels 0-4, week by week, Sunday → Saturday.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Calendar {
    pub cells: Vec<u8>,
    pub total: u64,
}

/// Calendar fetcher with a per-process cache keyed by login.
#[derive(Debug, Clone, Default)]
pub struct GitHubContributions {
    config: GitHubContributionsConfig,
    // ponytail: per-process memory cache; move to laravel cache to share across workers.
    cache: Arc<Mutex<HashMap<String, (Calendar, Instant)>>>,
}

impl GitHubContributions {
    #[must_use]
    pub fn new(config: GitHubContributionsConfig) -> Self {
        Self {
            config,
            cache: Arc::default(),
        }
    }

    /// The calendar for a login; empty on a missing token or any failure.
    pub async fn fetch(&self, login: &str) -> Calendar {
        let Some(token) = self.config.token.as_deref().filter(|t| !t.is_empty()) else {
            tracing_warn("no API token configured; returning an empty calendar");
            return Calendar::default();
        };
        let ttl = self.config.cache_ttl;
        if !ttl.is_zero()
            && let Some((calendar, at)) = self.cache.lock().ok().and_then(|c| c.get(login).cloned())
            && at.elapsed() < ttl
        {
            return calendar;
        }
        let calendar = self.request(login, token).await;
        // Only cache a real calendar: caching the failure sentinel would poison the TTL window.
        if !ttl.is_zero()
            && !calendar.cells.is_empty()
            && let Ok(mut cache) = self.cache.lock()
        {
            cache.insert(login.to_owned(), (calendar.clone(), Instant::now()));
        }
        calendar
    }

    async fn request(&self, login: &str, token: &str) -> Calendar {
        let Ok(response) = PendingRequest::new()
            .token(token)
            .header("User-Agent", &self.config.user_agent)
            .post("https://api.github.com/graphql")
            .json(json!({ "query": QUERY, "variables": { "login": login } }))
            .send()
            .await
        else {
            return Calendar::default();
        };
        if response.failed() {
            tracing_warn("request failed");
            return Calendar::default();
        }
        let body: Value = response.json().unwrap_or(Value::Null);
        if body["errors"].as_array().is_some_and(|e| !e.is_empty()) {
            tracing_warn("GraphQL returned errors");
            return Calendar::default();
        }
        parse_calendar(&body["data"]["user"]["contributionsCollection"]["contributionCalendar"])
    }
}

fn tracing_warn(message: &str) {
    eprintln!("[github-contributions] {message}");
}

/// Map `contributionCalendar` to column-major levels.
#[must_use]
pub fn parse_calendar(calendar: &Value) -> Calendar {
    if !calendar.is_object() {
        return Calendar::default();
    }
    let mut cells = Vec::new();
    for week in calendar["weeks"].as_array().into_iter().flatten() {
        let mut by_day = [0u8; 7];
        for day in week["contributionDays"].as_array().into_iter().flatten() {
            if let Some(slot) = day["weekday"]
                .as_u64()
                .and_then(|d| by_day.get_mut(usize::try_from(d).ok()?))
            {
                *slot = level(day["contributionLevel"].as_str().unwrap_or("NONE"));
            }
        }
        cells.extend(by_day);
    }
    Calendar {
        cells,
        total: calendar["totalContributions"].as_u64().unwrap_or(0),
    }
}

/// `FIRST_QUARTILE`…`FOURTH_QUARTILE` → 1…4, anything else → 0.
#[must_use]
pub fn level(value: &str) -> u8 {
    match value {
        "FIRST_QUARTILE" => 1,
        "SECOND_QUARTILE" => 2,
        "THIRD_QUARTILE" => 3,
        "FOURTH_QUARTILE" => 4,
        _ => 0,
    }
}

/// Reads env vars and registers a shared [`GitHubContributions`].
pub struct GitHubContributionsServiceProvider;

impl ServiceProvider for GitHubContributionsServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = GitHubContributionsConfig::default();
        config.set(GitHubContributionsConfig {
            token: env.get::<String>("GITHUB_TOKEN").filter(|t| !t.is_empty()),
            user_agent: env
                .get("GITHUB_CONTRIBUTIONS_USER_AGENT")
                .unwrap_or(defaults.user_agent),
            cache_ttl: env
                .get::<u64>("GITHUB_CONTRIBUTIONS_CACHE_TTL")
                .map_or(defaults.cache_ttl, Duration::from_secs),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<GitHubContributionsConfig>().clone();
        app.instance(GitHubContributions::new(config));
    }
}
