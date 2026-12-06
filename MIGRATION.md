# Upgrading `solaredge` from 0.10 to 0.11

Version 0.11 uses SolarEdge Monitoring API V2. Upgrade the dependency, obtain V2 credentials, and update your request and response types. SolarEdge shut down V1 on November 3, 2026. V1 keys cannot be converted to V2 credentials. [SolarEdge migration guide](https://api-docs.solaredge.com/docs/developer-platform/mxj41549n0nxk-migrating-from-v1-to-v2)

```toml
[dependencies]
solaredge = "0.11"
```

You can continue to use your existing `HttpClientAdapter` implementation. Both `Client::new` and `Client::new_with_client` now take a `Credentials` value in place of the V1 key string. The examples below use `http-adapter-reqwest` 0.4.

## Replace your V1 credentials

| What you used in 0.10 | What to set up in 0.11 |
| --- | --- |
| An installer or company account API key | Create a **Fleet Access** application, link the fleet, and pass the new application key as `Credentials::FleetKey`. |
| A site key from an installer or business partner for sites they manage | Arrange the site or account association with your partner, then read the associated sites through a Fleet Access application. |
| A site key for your own home, or keys supplied by individual homeowners | Create a **Site Access** application. Each site owner authorizes the application for each site. Pass that site's OAuth access token as `Credentials::SiteBearer`. |

[Developer console](https://developer.solaredge.com/) · [Homeowner authorization](https://api-docs.solaredge.com/docs/developer-platform/6m1ly9bdp9egs-migrating-from-site-api-keys-to-o-auth) · [Partner associations](https://api-docs.solaredge.com/docs/developer-platform/vv9ec5thf2nr0-migrating-from-shared-site-api-keys-to-associated-accounts)

### Fleet Access

Supply the V2 application key. `sites_list` is a Fleet Access operation and returns one page. Change `start_index` and `size` to `page` and `sites_in_page`. Pages start at 1, and page sizes default to 50 with a maximum of 1,000. The V2 filters are `name`, `group`, `state`, and `city`. Port any remaining V1 sorting or filtering logic to your application.

```rust,no_run
use http_adapter_reqwest::ReqwestAdapter;
use solaredge::{Client, Credentials, SitesList};

async fn list_site_ids() -> Result<Vec<u64>, Box<dyn std::error::Error>> {
    let key = std::env::var("SOLAREDGE_FLEET_KEY")?;
    let client = Client::<ReqwestAdapter>::new(Credentials::FleetKey(key));
    let mut ids = Vec::new();

    for page in 1.. {
        let response = client.sites_list(&SitesList {
            page: Some(page),
            sites_in_page: Some(100),
            ..Default::default()
        }).await?;
        let received = response.sites.len();
        ids.extend(response.sites.into_iter().map(|site| site.site_id));
        if received < 100 {
            break;
        }
    }

    Ok(ids)
}
```

### Site Access for homeowners

1. Register your callback URL in the developer console. Enable `SITE_DATA` for site measurements and add `DEVICE_DATA` for inverter, meter, and battery reads. Keep the application secret on your backend.
2. Generate a fresh, unpredictable value for each authorization attempt and store it with the initiating session. Redirect the owner's browser to `oauth.authorization_url(&state)`. SolarEdge echoes the value in `external_id`.
3. On your registered callback, consume the pending state and pass the callback query and saved value to `Authorization::from_query`. Exchange the single-use code and store the returned tokens and their expiration with the authorized site ID.

```rust,no_run
use http_adapter_reqwest::ReqwestAdapter;
use solaredge::{Authorization, OAuthClient, Tokens};

async fn complete_authorization(
    callback_query: &str,
    saved_state: &str,
) -> Result<(u64, Tokens), Box<dyn std::error::Error>> {
    let oauth = OAuthClient::<ReqwestAdapter>::new(
        std::env::var("CLIENT_ID")?,
        std::env::var("CLIENT_SECRET")?,
    );
    let authorization = Authorization::from_query(callback_query, saved_state)?;
    let site_id = authorization.site_id();
    let tokens = oauth.exchange_code(authorization).await?;
    Ok((site_id, tokens))
}
```

After storing the grant, create a client with `Credentials::SiteBearer(tokens.access_token)` and call `site_details(site_id)` to check access. If your application already obtains its own SolarEdge access tokens, supply them directly to `Client`.

Schedule renewal using `tokens.expires_after()`. SolarEdge documents a two-hour access-token lifetime. Call `OAuthClient::refresh` before expiration, serialize refreshes for each grant, and save the new token pair together before updating the data client with `set_credentials`. The app owns token storage and scheduling. A refresh token expires after 14 days without use, at which point the owner must consent again. [SolarEdge authentication](https://api-docs.solaredge.com/docs/developer-platform/g09jmvp5t2cok-authentication)

## Port time ranges and measurement reads

`DateTimeRange` now contains offset-aware `from` and `to` bounds of type `jiff::ZonedDateTime`. Build both bounds in the site's timezone when migrating a local-day report. The two offsets can differ across a daylight saving transition. Use `jiff = "1"` with timezone database support to construct named-zone bounds as shown below. [Request types](src/api/request.rs)

```rust,no_run
use http_adapter_reqwest::ReqwestAdapter;
use jiff::civil::date;
use solaredge::{Client, DateTimeRange, EnergyUnit, Resolution, SiteEnergy};

async fn daily_energy(
    client: &Client<ReqwestAdapter>,
    site_id: u64,
    site_timezone: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let range = DateTimeRange {
        from: date(2026, 3, 29).in_tz(site_timezone)?,
        to: date(2026, 3, 30).in_tz(site_timezone)?,
    };
    let energy = client.site_energy(site_id, &SiteEnergy {
        range,
        resolution: Some(Resolution::Day),
        unit: Some(EnergyUnit::Kwh),
    }).await?;

    for sample in energy.values {
        if let Some(value) = sample.value {
            println!("{}: {value} {}", sample.timestamp, energy.unit);
        }
    }
    Ok(())
}
```

- Replace `TimeUnit::QuarterOfAnHour` with `Resolution::QuarterHour` for energy or `PowerResolution::QuarterHour` for power. Set `Resolution::Day` explicitly if you relied on V1's daily site-energy default. V2 defaults to quarter-hour.
- Site energy and power now return `Measurements` with `period`, `resolution`, `unit`, and timestamped `values`. Keep `None` samples distinct from measured zero and use the returned unit for display or conversion.
- `site_time_frame_energy` returns the sum of reported intervals in the requested window using `Resolution::Total`. Recheck comparisons that relied on V1's on-grid calculation for storage sites. For an onboard lifetime production counter, use `site_lifetime_energy`. Gaps in reporting can make interval sums lower than the counter.
- `site_data_period` returns `Option<DataPeriod>`. A populated result contains the first and last site-local dates. An empty result means the response contained no usable production sample for the period lookup. [SolarEdge measurement changes](https://api-docs.solaredge.com/docs/developer-platform/mxj41549n0nxk-migrating-from-v1-to-v2)

## Find the V2 equivalent of a 0.10 method

| 0.10 method | 0.11 replacement |
| --- | --- |
| `sites_list` | `sites_list(&SitesList { .. })` returns `SitePage`. Read its `sites` and `count`. |
| `site_details` | Same call. Read common metadata under `details.site`, including `details.site.site_id`. |
| `site_energy` | `site_energy(id, &SiteEnergy { range, resolution, unit })`. |
| `site_power` | `site_power(id, &SitePower { range, resolution, unit })`. |
| `site_time_frame_energy` | `site_time_frame_energy(id, range)` takes an owned `DateTimeRange` in place of `SiteTotalEnergy`. |
| `site_data_period` | Same call. Handle `None` for sites without reportable data. |
| `site_overview` | `site_overview(id, &range)` returns production and consumption for the requested window. Read a recent `site_power` window for the latest power sample and use `site_lifetime_energy` for the lifetime counter. |
| `site_energy_bulk`, `site_time_frame_energy_bulk`, `site_data_period_bulk`, `site_power_bulk`, `site_overview_bulk` | Call the corresponding single-site method for each site ID. |
| `site_power_details`, `site_energy_details` | Use `meter_telemetry(id, serials, &TelemetryQuery { range, resolution })`. The result groups measurements by serial number. Quarter-hour and hourly buckets include power and energy where available. Daily and coarser buckets carry energy. Recheck dashboards that depended on V1 virtual meter series such as self-consumption. |
| `site_meters` | Use `meter_lifetime_energy(id, serials, &range, meters)` for onboard counters and `site_devices(id, &[DeviceType::Meter])` for metadata. Use `MeterType::Export` and `MeterType::Import` for the old feed-in and purchased directions. |
| `site_inventory`, `equipment_list` | Use `site_devices(id, types)`. Pass an empty type list for the default inverter inventory. For a full inventory, pass the types you need, such as `Inverter`, `Battery`, `Meter`, `Gateway`, and `Sensor`. |
| `equipment_data` | Use `inverter_telemetry` for interval measurements, `inverter_status` for operating mode, temperature, and power limit, and `inverter_lifetime_energy` or `inverters_lifetime_energy` for onboard counters. V2 omits raw DC voltage, ground-fault resistance, and raw per-phase readings. |
| `site_storage_data` | Use `storage_telemetry` for interval measurements, `storage_status` for battery state and temperature, and `storage_lifetime_energy` for lifetime charge and discharge counters. |
| `site_env_benefits` | Use `site_env_benefits(id, SystemUnits::Metric)` or `SystemUnits::Imperial`. Read `co2_emissions` and `ev_miles`. V1 tree and light-bulb fields have been removed. |
| `site_current_power_flow` | Same call for a snapshot. Check `updated_at` before displaying it. For live readings, call `start_live_power_flow(id)` and poll at the returned `refresh_rate` in seconds. Power flow requires Business Pro or Enterprise. |

An empty serial slice on the multi-device methods requests data for the site. Pass serials such as `&["SERIAL-1", "SERIAL-2"]` to select specific devices. For removed multi-site methods, start with sequential requests or use bounded concurrency. Keep results and errors associated with their site IDs. A read across N sites now uses N requests, and Site Access requires the correct token for each site. [V2 client methods](src/client.rs) · [SolarEdge endpoint mapping](https://api-docs.solaredge.com/docs/developer-platform/mxj41549n0nxk-migrating-from-v1-to-v2)

## Update error handling and verify your upgrade

Change matches on `Error::Api(status, body)` to `Error::Api(error)`. Inspect `error.status`, `error.details`, `error.request_id`, and `error.retry_after`. The optional `body` holds the original data API response. Handle rate-limit 429s using `Retry-After`. A credit-limit 429 has no `Retry-After` and requires waiting for credits to reset or changing the tier. For a 403, check the site grant, requested scopes, and endpoint tier before retrying. [Error types](src/error.rs) · [SolarEdge tiers and rate limits](https://api-docs.solaredge.com/docs/developer-platform/pwh8p4k2wtajh-tiers-and-rate-limits)

Before switching a scheduled job or dashboard over, verify that it can read a known site with its new credentials. Compare a day's energy against SolarEdge Monitoring using the same site-local window and unit. If you use Site Access, verify that a read also succeeds after token rotation. Review the request budget if you previously relied on multi-site bulk calls.
