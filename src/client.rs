use std::fmt;

use http_adapter::HttpClientAdapter;
use http_adapter::http::header::{AUTHORIZATION, HeaderValue};
use http_adapter::http::{Method, Request};
use jiff::{Timestamp, tz::TimeZone};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::api::enums::{DeviceType, MeterType, Resolution, SystemUnits};
use crate::api::request::{DateTimeRange, InverterStatusQuery, SiteEnergy, SitePower, SitesList, TelemetryQuery};
use crate::response::{Measurements, equipment, site};
use crate::{ApiError, Error};

pub(crate) const BASE_URL: &str = "https://monitoringapi.solaredge.com/v2/";

#[derive(Clone)]
pub enum Credentials {
	/// Application API key for Fleet Access.
	FleetKey(String),
	/// OAuth access token for a single authorized site.
	SiteBearer(String),
}

/// Asynchronous SolarEdge Monitoring V2 client.
#[derive(Clone)]
pub struct Client<C> {
	client: C,
	credentials: Credentials,
}

impl<C: fmt::Debug> fmt::Debug for Client<C> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("Client").field("client", &self.client).finish_non_exhaustive()
	}
}

impl<C: HttpClientAdapter> Client<C> {
	pub fn new(credentials: Credentials) -> Self
	where
		C: Default,
	{
		Self::new_with_client(C::default(), credentials)
	}

	pub fn new_with_client(client: C, credentials: Credentials) -> Self {
		Self { client, credentials }
	}

	/// Replace the credentials after an OAuth refresh or Fleet key rotation.
	pub fn set_credentials(&mut self, credentials: Credentials) {
		self.credentials = credentials;
	}

	/// Return one page. Fleet Access is required.
	pub async fn sites_list(&self, params: &SitesList<'_>) -> Result<site::SitePage, Error<C::Error>> {
		let page: site::SiteListResponse = self.get("sites", params).await?;
		Ok(page.sites)
	}

	pub async fn site_details(&self, site_id: u64) -> Result<site::Details, Error<C::Error>> {
		self.get(&format!("sites/{site_id}"), ()).await
	}

	pub async fn site_energy(&self, site_id: u64, params: &SiteEnergy) -> Result<Measurements, Error<C::Error>> {
		self.get(&format!("sites/{site_id}/energy"), params).await
	}

	pub async fn site_power(&self, site_id: u64, params: &SitePower) -> Result<Measurements, Error<C::Error>> {
		self.get(&format!("sites/{site_id}/power"), params).await
	}

	/// Sum the energy reported for this range. See `site_lifetime_energy` for the
	/// onboard lifetime counter.
	pub async fn site_time_frame_energy(&self, site_id: u64, range: DateTimeRange) -> Result<Measurements, Error<C::Error>> {
		self
			.site_energy(
				site_id,
				&SiteEnergy {
					range,
					resolution: Some(Resolution::Total),
					unit: None,
				},
			)
			.await
	}

	/// Return the site-local dates of the first and last reported energy readings.
	///
	/// Per the [SolarEdge migration guide], the all-history `TOTAL` response's
	/// period bounds are the availability dates when the first value is present.
	/// An empty list or a null first value indicates no data and the bounds echo
	/// the request.
	///
	/// [SolarEdge migration guide]: https://api-docs.solaredge.com/docs/developer-platform/mxj41549n0nxk-migrating-from-v1-to-v2
	pub async fn site_data_period(&self, site_id: u64) -> Result<Option<site::DataPeriod>, Error<C::Error>> {
		let range = DateTimeRange {
			from: Timestamp::from_second(946_684_800)
				.expect("2000-01-01")
				.to_zoned_datetime(TimeZone::UTC),
			to: Timestamp::now().to_zoned_datetime(TimeZone::UTC),
		};
		let energy = self.site_time_frame_energy(site_id, range).await?;
		Ok(energy
			.values
			.first()
			.and_then(|sample| sample.value)
			.map(|_| site::DataPeriod {
				start_date: energy.period.from.date(),
				end_date: energy.period.to.date(),
			}))
	}

	pub async fn site_lifetime_energy(&self, site_id: u64) -> Result<site::LifetimeEnergy, Error<C::Error>> {
		self.get(&format!("sites/{site_id}/lifetime-energy"), ()).await
	}

	pub async fn site_overview(&self, site_id: u64, range: &DateTimeRange) -> Result<site::Overview, Error<C::Error>> {
		self.get(&format!("sites/{site_id}/overview"), range).await
	}

	pub async fn site_env_benefits(&self, site_id: u64, unit: SystemUnits) -> Result<site::EnvBenefits, Error<C::Error>> {
		self
			.get(&format!("sites/{site_id}/environmental-benefits"), [("unit", unit)])
			.await
	}

	/// Discover devices of the given types. An empty slice uses the server default (inverters).
	pub async fn site_devices(&self, site_id: u64, types: &[DeviceType]) -> Result<Vec<equipment::Device>, Error<C::Error>> {
		let params = types.iter().map(|kind| ("types", kind.as_str())).collect::<Vec<_>>();
		self.get(&format!("sites/{site_id}/devices"), params).await
	}

	/// Read a single device, including its parent where available.
	pub async fn site_device(&self, site_id: u64, serial: &str) -> Result<equipment::Device, Error<C::Error>> {
		let serial = utf8_percent_encode(serial, NON_ALPHANUMERIC);
		self.get(&format!("sites/{site_id}/devices/{serial}"), ()).await
	}

	pub async fn meter_telemetry(
		&self,
		site_id: u64,
		serials: &[&str],
		params: &TelemetryQuery,
	) -> Result<equipment::MeterTelemetry, Error<C::Error>> {
		self.get(&device_path(site_id, "meters", serials, "telemetry"), params).await
	}

	pub async fn storage_telemetry(
		&self,
		site_id: u64,
		serials: &[&str],
		params: &TelemetryQuery,
	) -> Result<equipment::StorageTelemetry, Error<C::Error>> {
		self.get(&device_path(site_id, "storage", serials, "telemetry"), params).await
	}

	pub async fn inverter_telemetry(
		&self,
		site_id: u64,
		serials: &[&str],
		params: &TelemetryQuery,
	) -> Result<equipment::InverterTelemetry, Error<C::Error>> {
		self
			.get(&device_path(site_id, "inverters", serials, "telemetry"), params)
			.await
	}

	pub async fn storage_status(
		&self,
		site_id: u64,
		serials: &[&str],
		range: &DateTimeRange,
	) -> Result<equipment::StorageStatus, Error<C::Error>> {
		self.get(&device_path(site_id, "storage", serials, "status"), range).await
	}

	pub async fn inverter_status(
		&self,
		site_id: u64,
		serials: &[&str],
		params: &InverterStatusQuery,
	) -> Result<equipment::InverterStatus, Error<C::Error>> {
		self.get(&device_path(site_id, "inverters", serials, "status"), params).await
	}

	pub async fn meter_lifetime_energy(
		&self,
		site_id: u64,
		serials: &[&str],
		range: &DateTimeRange,
		meters: &[MeterType],
	) -> Result<Vec<equipment::MeterLifetimeEnergy>, Error<C::Error>> {
		#[derive(Serialize)]
		struct Query<'a> {
			#[serde(flatten)]
			range: &'a DateTimeRange,
			meters: Option<String>,
		}
		let query = Query {
			range,
			meters: (!meters.is_empty()).then(|| meters.iter().map(|meter| meter.as_str()).collect::<Vec<_>>().join(",")),
		};
		let response: equipment::MeterCounters = self
			.get(&device_path(site_id, "meters", serials, "lifetime-energy"), query)
			.await?;
		Ok(response.meters)
	}

	pub async fn storage_lifetime_energy(
		&self,
		site_id: u64,
		serials: &[&str],
		range: &DateTimeRange,
	) -> Result<Vec<equipment::StorageLifetimeEnergy>, Error<C::Error>> {
		let response: equipment::StorageCounters = self
			.get(&device_path(site_id, "storage", serials, "lifetime-energy"), range)
			.await?;
		Ok(response.batteries)
	}

	pub async fn inverters_lifetime_energy(
		&self,
		site_id: u64,
		range: &DateTimeRange,
	) -> Result<Vec<equipment::InverterLifetimeEnergy>, Error<C::Error>> {
		let response: equipment::InverterCounters = self
			.get(&device_path(site_id, "inverters", &[], "lifetime-energy"), range)
			.await?;
		Ok(response.inverters)
	}

	pub async fn inverter_lifetime_energy(
		&self,
		site_id: u64,
		serial: &str,
		range: &DateTimeRange,
	) -> Result<equipment::InverterLifetimeEnergySeries, Error<C::Error>> {
		self
			.get(&device_path(site_id, "inverters", &[serial], "lifetime-energy"), range)
			.await
	}

	/// Read the latest sample. Requires Business Pro or Enterprise.
	pub async fn site_current_power_flow(&self, site_id: u64) -> Result<site::PowerFlow, Error<C::Error>> {
		self.get(&format!("sites/{site_id}/power-flow"), ()).await
	}

	/// Activate a live session. Poll `site_current_power_flow` at the returned interval.
	/// Requires Business Pro or Enterprise.
	pub async fn start_live_power_flow(&self, site_id: u64) -> Result<site::LivePowerFlow, Error<C::Error>> {
		self.fetch(Method::POST, &format!("sites/{site_id}/power-flow"), ()).await
	}

	async fn get<R: DeserializeOwned>(&self, path: &str, params: impl Serialize) -> Result<R, Error<C::Error>> {
		self.fetch(Method::GET, path, params).await
	}

	async fn fetch<R: DeserializeOwned>(&self, method: Method, path: &str, params: impl Serialize) -> Result<R, Error<C::Error>> {
		let query = serde_urlencoded::to_string(params)?;
		let uri = if query.is_empty() {
			format!("{BASE_URL}{path}")
		} else {
			format!("{BASE_URL}{path}?{query}")
		};

		let (header, value) = match &self.credentials {
			Credentials::FleetKey(key) => (
				http_adapter::http::header::HeaderName::from_static("x-api-key"),
				HeaderValue::from_str(key),
			),
			Credentials::SiteBearer(token) => (AUTHORIZATION, HeaderValue::from_str(&format!("Bearer {token}"))),
		};
		let mut value = value.map_err(|_| Error::InvalidCredential)?;
		value.set_sensitive(true);
		let request = Request::builder()
			.method(method)
			.uri(uri)
			.header(header, value)
			.body(Vec::new())?;
		let response = self.client.execute(request).await.map_err(Error::HttpRequest)?;
		if !response.status().is_success() {
			return Err(Error::Api(Box::new(ApiError::from_response(&response))));
		}
		Ok(serde_json::from_slice(response.body())?)
	}
}

/// An empty selection uses the site-wide endpoint. Commas between serials are
/// the server's list delimiter, so encode the serials individually.
fn device_path(site_id: u64, device: &str, serials: &[&str], operation: &str) -> String {
	if serials.is_empty() {
		format!("sites/{site_id}/{device}/{operation}")
	} else {
		let serials = serials
			.iter()
			.map(|serial| utf8_percent_encode(serial, NON_ALPHANUMERIC).to_string())
			.collect::<Vec<_>>()
			.join(",");
		format!("sites/{site_id}/{device}/{serials}/{operation}")
	}
}
