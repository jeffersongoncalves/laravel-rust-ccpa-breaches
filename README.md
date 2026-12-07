![Laravel Rust CCPA Breaches](banners/laravel-rust-ccpa-breaches.png)

# Laravel Rust CCPA Breaches

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-ccpa-breaches?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-ccpa-breaches/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-ccpa-breaches/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-ccpa-breaches/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-ccpa-breaches?style=flat-square)](LICENSE.md)

California data breach notices (Cal. Civ. Code §1798.82) for [Laravel for Rust](https://laravel.com/rust): register a breach of the security of the system, assess whether residents must be told, notify them "in the most expedient time possible and without unreasonable delay" by a target you set (California fixes no number of days), hold the notice while law enforcement asks (§1798.82(c)), send the Attorney General a sample copy above 500 residents (§1798.82(f)), build the notice in the statutory format (§1798.82(d)(1)) and list what's overdue.

Rust port of [jeffersongoncalves/laravel-ccpa-breaches](https://github.com/jeffersongoncalves/laravel-ccpa-breaches).

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.
>
> This crate gives you tooling. It does not make you compliant on its own. Other states have their own breach laws.

## Installation

```toml
[dependencies]
laravel-rust-ccpa-breaches = { git = "https://github.com/jeffersongoncalves/laravel-rust-ccpa-breaches" }
```

```rust
providers.add(laravel_rust_ccpa_breaches::CcpaBreachesServiceProvider); // migration + ccpa:breaches-overdue
```

| Env | Default | |
|---|---|---|
| `CCPA_BREACHES_TARGET_DAYS` | `30` | Your own target to notify residents; empty turns the overdue alerts off |
| `CCPA_BREACHES_ATTORNEY_GENERAL_THRESHOLD` | `500` | Above this many residents, the Attorney General sample is owed |

## Usage

```rust
use laravel_rust_ccpa_breaches::{self as breaches, Details};

let mut breach = breaches::open("Stolen laptop", None, Details {
    what_happened: Some("A laptop was stolen.".into()),
    data_categories: Some(vec!["name".into(), "Social Security number".into()]),
    affected_residents: Some(800),
    what_we_are_doing: Some("Remote wipe.".into()),
    what_you_can_do: Some("Freeze your credit.".into()),
    ..Details::default()
}).await?;

breaches::delay_for_law_enforcement(&mut breach, "Police investigation").await?; // no overdue alert
breaches::assess(&mut breach, true, Some("Unencrypted SSNs")).await?;           // notification required
breaches::notify_residents(&mut breach, None, false).await?;                     // true = substitute notice (§1798.82(j))
breaches::notify_attorney_general(&mut breach, Some("AG-1"), None).await?;       // > 500 residents
breaches::close(&mut breach).await?;

breaches::notice(&breach, "privacy@example.com");  // [("title", "Notice of Data Breach"), ("What Happened?", ..), ..]
breaches::pending().await?;                         // still owing a notice
breaches::overdue().await?;                         // residents not told by your target
```

```bash
your-app ccpa:breaches-overdue
```

## Errors

Every function returns `laravel::Result`: closing a breach not assessed, or still owing the residents' or the Attorney General's notice, is an error. Differences from the PHP package: no `BreachOpened`/`BreachOverdue` events (call `overdue()`); `notice` returns the headings in order as a list.

## Testing

```bash
cargo test
```

On Windows, run the database tests in Docker (`rust:1`); SQLite paths on `D:\` trip the test database.

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
