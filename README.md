![Laravel Rust GitHub Contributions](banners/laravel-rust-github-contributions.png)

# Laravel Rust GitHub Contributions

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-github-contributions?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-github-contributions/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-github-contributions/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-github-contributions/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-github-contributions?style=flat-square)](LICENSE.md)

A user's GitHub contribution calendar for [Laravel for Rust](https://laravel.com/rust). One GraphQL call becomes a flat list of levels from 0 to 4, ordered week by week and Sunday to Saturday (the order GitHub draws its heatmap in). Results are cached per login. Failures return an empty calendar instead of an error and are never cached. Built on the framework's HTTP client — `laravel::http::client::fake()` works in your tests.

Rust port of [jeffersongoncalves/laravel-github-contributions](https://github.com/jeffersongoncalves/laravel-github-contributions). The cache lives in process memory.

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-github-contributions = { git = "https://github.com/jeffersongoncalves/laravel-rust-github-contributions" }
```

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(laravel_rust_github_contributions::GitHubContributionsServiceProvider);
    })
```

## Configuration

| Env | Default | Meaning |
|---|---|---|
| `GITHUB_TOKEN` | — | Required by GitHub's GraphQL API (no token = empty calendar) |
| `GITHUB_CONTRIBUTIONS_USER_AGENT` | `laravel-github-contributions` | |
| `GITHUB_CONTRIBUTIONS_CACHE_TTL` | `3600` | Seconds, `0` = no cache |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_github_contributions::GitHubContributions;

async fn heatmap(gh: Inject<GitHubContributions>) -> String {
    let calendar = gh.fetch("octocat").await;
    // 7 cells per week column; level 0 = none, 4 = most
    calendar
        .cells
        .chunks(7)
        .map(|week| week.iter().map(|l| format!(r#"<i class="l{l}"></i>"#)).collect::<String>())
        .map(|col| format!("<div>{col}</div>"))
        .collect::<String>()
        + &format!("<p>{} contributions</p>", calendar.total)
}
```

`parse_calendar` (a raw `contributionCalendar` value mapped to a `Calendar`) and `level` (`FIRST_QUARTILE`…`FOURTH_QUARTILE` mapped to 1…4) are public too.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
