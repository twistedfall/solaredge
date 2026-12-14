use jiff::ZonedDateTime;
use serde::Serialize;

use super::datetime;
use super::enums::{EnergyUnit, PowerResolution, PowerUnit, Resolution};

/// Filters and one-based pagination for Fleet Access site discovery.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct SitesList<'a> {
	pub page: Option<u32>,
	pub sites_in_page: Option<u32>,
	pub name: Option<&'a str>,
	pub group: Option<&'a str>,
	pub state: Option<&'a str>,
	pub city: Option<&'a str>,
}

/// Measurement window. Each bound carries its own UTC offset.
#[derive(Debug, Clone, Serialize)]
pub struct DateTimeRange {
	#[serde(with = "datetime")]
	pub from: ZonedDateTime,
	#[serde(with = "datetime")]
	pub to: ZonedDateTime,
}

#[derive(Debug, Clone, Serialize)]
pub struct SiteEnergy {
	#[serde(flatten)]
	pub range: DateTimeRange,
	pub resolution: Option<Resolution>,
	pub unit: Option<EnergyUnit>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SitePower {
	#[serde(flatten)]
	pub range: DateTimeRange,
	pub resolution: Option<PowerResolution>,
	pub unit: Option<PowerUnit>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TelemetryQuery {
	#[serde(flatten)]
	pub range: DateTimeRange,
	pub resolution: Option<Resolution>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InverterStatusQuery {
	#[serde(flatten)]
	pub range: DateTimeRange,
	pub resolution: Option<PowerResolution>,
}
