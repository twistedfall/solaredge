use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Resolution {
	QuarterHour,
	Hour,
	Day,
	Week,
	Month,
	Year,
	Total,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PowerResolution {
	QuarterHour,
	Hour,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum PowerUnit {
	W,
	KW,
	MW,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum EnergyUnit {
	Wh,
	Kwh,
	Mwh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum SystemUnits {
	Metric,
	Imperial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DeviceType {
	Inverter,
	Battery,
	BatteryModule,
	Optimizer,
	Meter,
	EvCharger,
	Bui,
	Gateway,
	Sensor,
	#[serde(other)]
	Unknown,
}

impl DeviceType {
	pub(crate) fn as_str(self) -> &'static str {
		match self {
			Self::Inverter => "INVERTER",
			Self::Battery => "BATTERY",
			Self::BatteryModule => "BATTERY_MODULE",
			Self::Optimizer => "OPTIMIZER",
			Self::Meter => "METER",
			Self::EvCharger => "EV_CHARGER",
			Self::Bui => "BUI",
			Self::Gateway => "GATEWAY",
			Self::Sensor => "SENSOR",
			Self::Unknown => "UNKNOWN",
		}
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterType {
	Production,
	Consumption,
	Import,
	Export,
	ExternalProduction,
}

impl MeterType {
	pub(crate) fn as_str(self) -> &'static str {
		match self {
			Self::Production => "PRODUCTION",
			Self::Consumption => "CONSUMPTION",
			Self::Import => "IMPORT",
			Self::Export => "EXPORT",
			Self::ExternalProduction => "EXTERNAL_PRODUCTION",
		}
	}
}
