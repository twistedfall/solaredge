use jiff::ZonedDateTime;
use jiff::civil::Date;
use serde::Deserialize;

use crate::api::datetime;
use crate::api::enums::SystemUnits;

#[derive(Debug, Deserialize)]
pub(crate) struct SiteListResponse {
	pub sites: SitePage,
}

#[derive(Debug, Deserialize)]
pub struct SitePage {
	pub count: usize,
	#[serde(rename = "site")]
	pub sites: Vec<SiteMetadata>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteMetadata {
	pub site_id: u64,
	pub name: Option<String>,
	/// Installed PV peak power in kWp.
	pub peak_power: Option<f64>,
	/// The API documents both date-only and offset timestamp representations.
	pub installation_date: Option<String>,
	pub location: Option<Location>,
	pub activation_status: Option<String>,
	pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Location {
	pub address: Option<String>,
	pub address2: Option<String>,
	pub latitude: Option<f64>,
	pub longitude: Option<f64>,
	pub city: Option<String>,
	pub state: Option<String>,
	pub state_code: Option<String>,
	pub zip: Option<String>,
	pub country: Option<String>,
	pub country_code: Option<String>,
	pub timezone: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Details {
	#[serde(flatten)]
	pub site: SiteMetadata,
	pub account_id: Option<u64>,
	#[serde(default, deserialize_with = "datetime::deserialize_optional")]
	pub last_update_time: Option<ZonedDateTime>,
	pub cellular_plan_expiration_date: Option<String>,
	/// Permission to operate date, in milliseconds since the Unix epoch.
	pub pto_date: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataPeriod {
	pub start_date: Date,
	pub end_date: Date,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
	pub site_id: u64,
	pub production: Option<Production>,
	pub consumption: Option<Consumption>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Production {
	pub total: Option<f64>,
	#[serde(alias = "units")]
	pub unit: Option<String>,
	pub to_self_consumption: Option<f64>,
	pub to_storage: Option<f64>,
	pub to_grid: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Consumption {
	pub total: Option<f64>,
	#[serde(alias = "units")]
	pub unit: Option<String>,
	pub from_pv: Option<f64>,
	pub from_storage: Option<f64>,
	pub from_grid: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LifetimeEnergy {
	pub energy: Option<f64>,
	pub unit: String,
	#[serde(default, deserialize_with = "datetime::deserialize_optional")]
	pub last_update_time: Option<ZonedDateTime>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvBenefits {
	#[serde(rename = "co2Emissions")]
	pub co2_emissions: Option<f64>,
	pub ev_miles: Option<f64>,
	pub unit: SystemUnits,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerFlow {
	#[serde(default, deserialize_with = "datetime::deserialize_optional")]
	pub updated_at: Option<ZonedDateTime>,
	/// Sampling interval in seconds.
	pub refresh_rate: u32,
	pub unit: String,
	pub pv: Option<PowerFlowElement>,
	pub load: Option<PowerFlowElement>,
	pub storage: Option<StoragePowerFlow>,
	pub grid: Option<GridPowerFlow>,
}

#[derive(Debug, Deserialize)]
pub struct PowerFlowElement {
	pub active: bool,
	pub power: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoragePowerFlow {
	#[serde(flatten)]
	pub element: PowerFlowElement,
	pub status: Option<String>,
	pub charge_level: Option<u8>,
}

#[derive(Debug, Deserialize)]
pub struct GridPowerFlow {
	#[serde(flatten)]
	pub element: PowerFlowElement,
	pub status: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LivePowerFlow {
	pub status: String,
	/// Sampling interval in seconds.
	pub refresh_rate: u32,
}
