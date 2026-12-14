use jiff::ZonedDateTime;
use serde::Deserialize;

use super::{datetime, enums::Resolution};

pub mod equipment;
pub mod site;

#[derive(Debug, Deserialize)]
pub struct Period {
	#[serde(with = "datetime")]
	pub from: ZonedDateTime,
	#[serde(with = "datetime")]
	pub to: ZonedDateTime,
}

#[derive(Debug, Deserialize)]
pub struct Sample<T = f64> {
	#[serde(with = "datetime")]
	pub timestamp: ZonedDateTime,
	pub value: Option<T>,
}

#[derive(Debug, Deserialize)]
pub struct Measurements {
	pub period: Period,
	pub unit: String,
	pub resolution: Resolution,
	pub values: Vec<Sample>,
}

#[derive(Debug, Deserialize)]
pub struct Series<T = f64> {
	/// Codes and operating modes have no unit.
	pub unit: Option<String>,
	pub values: Vec<Sample<T>>,
}
