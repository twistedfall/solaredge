# solaredge

[![Build Status](https://github.com/twistedfall/solaredge/actions/workflows/solaredge.yml/badge.svg)](https://github.com/twistedfall/solaredge/actions/workflows/solaredge.yml)
[![Documentation](https://docs.rs/solaredge/badge.svg)](https://docs.rs/solaredge)
[![Crates.io](https://img.shields.io/crates/v/solaredge)](https://crates.io/crates/solaredge)
![Maintenance](https://img.shields.io/badge/maintenance-passively--maintained-yellowgreen.svg)

[Support the project](https://github.com/sponsors/twistedfall) | [Documentation](https://docs.rs/solaredge)


## Usage

Run:
```shell
cargo add solaredge
```
Or add to your Cargo.toml:
```toml
[dependencies]
solaredge = "0.11.0"
```

## Asynchronous SolarEdge API client for Rust

Read site and equipment data from the [SolarEdge Monitoring API V2](https://api-docs.solaredge.com/docs/developer-platform/mxj41549n0nxk-migrating-from-v1-to-v2). The client works with any `HttpClientAdapter` implementation, including [http-adapter-reqwest](https://crates.io/crates/http-adapter-reqwest).

```sh
cargo add http-adapter-reqwest
```

### Homeowner Site Access

Create a Site Access application in the [SolarEdge developer console](https://developer.solaredge.com/). Configure your callback URL and select `SITE_DATA` for site measurements. Add `DEVICE_DATA` for equipment reads. Generate a fresh random state for each authorization attempt, store it with the initiating session, then open the authorization URL in the homeowner's browser. The site owner selects a site and grants access to the application. Repeat this once for each site.

```rust
use http_adapter_reqwest::ReqwestAdapter;
use solaredge::OAuthClient;

fn authorize_url(saved_state: &str) -> Result<String, std::env::VarError> {
    let oauth = OAuthClient::<ReqwestAdapter>::new(
        std::env::var("CLIENT_ID")?,
        std::env::var("CLIENT_SECRET")?,
    );
    Ok(oauth.authorization_url(saved_state).into())
}
```

On your registered callback, consume the pending state and validate the query returned by SolarEdge. Then exchange the code on the backend. The site ID comes from the callback. Keep the token pair and its expiration time in your backend's secret storage for that site.

```rust
use http_adapter_reqwest::ReqwestAdapter;
use solaredge::{Authorization, Client, Credentials, OAuthClient};

async fn site_details(
    oauth: &OAuthClient<ReqwestAdapter>,
    callback_query: &str,
    saved_state: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let authorization = Authorization::from_query(callback_query, saved_state)?;
    let site_id = authorization.site_id();
    let tokens = oauth.exchange_code(authorization).await?;
    // Save the token pair and its expiration in your backend.
    let client = Client::<ReqwestAdapter>::new(Credentials::SiteBearer(tokens.access_token));
    let site = client.site_details(site_id).await?;
    println!("Site {}", site.site.site_id);
    Ok(())
}
```

Use `OAuthClient::refresh` before the access token expires. SolarEdge rotates the refresh token on every exchange. Serialize refresh per site and save the new pair together before updating the data client with `set_credentials`. An unused refresh token expires after 14 days. The site owner then needs to authorize again. [SolarEdge authentication](https://api-docs.solaredge.com/docs/developer-platform/g09jmvp5t2cok-authentication)

### Fleet Access

Register a Fleet Access application and link a fleet you are authorized to read. Pass the application key to the client.

```rust
use http_adapter_reqwest::ReqwestAdapter;
use solaredge::{Client, Credentials, SitesList};

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::<ReqwestAdapter>::new(
        Credentials::FleetKey(std::env::var("SOLAREDGE_FLEET_KEY")?),
    );
    let mut params = SitesList {
        page: Some(1),
        sites_in_page: Some(100),
        ..Default::default()
    };
    loop {
        let page = client.sites_list(&params).await?;
        for site in &page.sites {
            println!("Site {}", site.site_id);
        }
        if page.sites.len() < 100 {
            break;
        }
        params.page = params.page.map(|page| page + 1);
    }
    Ok(())
}
```

### Migrating from 0.10

See the [migration guide](https://github.com/twistedfall/solaredge/blob/master/MIGRATION.md) for upgrade examples and replacements for every 0.10 client method.

- Use `Credentials::FleetKey` or `Credentials::SiteBearer` with V2 credentials. Homeowners authorize each site using OAuth.
- Pass a `DateTimeRange` with offset-aware bounds to measurement calls. The client preserves the response offsets and represents missing samples with `None`.
- Use `site_devices` for inventory or inverter discovery. Use the site-wide or selected-serial telemetry methods for inverter, meter and storage readings. Read device status and lifetime counters through the dedicated methods. V2 inverter telemetry omits raw DC voltage, ground-fault resistance and per-phase measurements.
- Replace `*_bulk` calls with bounded per-site requests. Keep each result associated with its site ID so a failed site can be handled independently. Use the site's own bearer token for OAuth.
- Use `site_overview` for a window summary and `site_lifetime_energy` for the production counter. `site_time_frame_energy` sums reported intervals for the requested window. For a live power-flow session, call `start_live_power_flow` and poll `site_current_power_flow` at the reported cadence. This requires Business Pro or Enterprise.
- Inspect `Error::Api` for the HTTP status, parsed details, request ID and `Retry-After` header. Respect that header for rate limits. A monthly credit-limit response returns 429 without the header and requires waiting for the next billing cycle or changing the tier. [SolarEdge limits](https://api-docs.solaredge.com/docs/developer-platform/pwh8p4k2wtajh-tiers-and-rate-limits)

### Verification

Run the offline suite with `cargo test`. For a live homeowner check, authorize with a fresh state in `external_id` and export `CLIENT_ID`, `CLIENT_SECRET`, `SOLAREDGE_OAUTH_STATE` and `SOLAREDGE_CALLBACK_QUERY` in your local shell. The callback query is everything after the question mark in the registered redirect URL. It contains a single-use code and should be handled as a secret. The test exchanges the code, reads the authorized site's details, refreshes the token and repeats the read.

```sh
cargo test --test tests live_site -- --ignored
```

To test Fleet discovery, export `SOLAREDGE_FLEET_KEY` and run `cargo test --test tests live_fleet -- --ignored`.

## License

LGPL-3.0
