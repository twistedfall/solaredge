use std::collections::BTreeMap;

use serde::Deserialize;

use super::{Measurements, Period, Sample, Series};
use crate::api::enums::{DeviceType, Resolution};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
	#[serde(rename = "type")]
	pub device_type: DeviceType,
	pub serial_number: Option<String>,
	pub manufacturer: Option<String>,
	pub model: Option<String>,
	pub part_number: Option<String>,
	pub power_model: Option<String>,
	pub created_at: Option<String>,
	pub firmware_version: Option<String>,
	pub firmware: Option<String>,
	pub connected_to: Option<String>,
	pub connected_to_name: Option<String>,
	pub parent: Option<DeviceParent>,
	pub active: Option<bool>,
	pub nameplate: Option<f64>,
	pub name: Option<String>,
	pub meter_type: Option<String>,
	pub form: Option<String>,
	pub communication_type: Option<String>,
	pub connected_optimizers: Option<u32>,
	pub id: Option<String>,
	pub sensor_type: Option<String>,
	pub measurement: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceParent {
	pub serial_number: Option<String>,
	#[serde(rename = "type")]
	pub device_type: DeviceType,
	pub name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct InverterTelemetry {
	pub inverters: BTreeMap<String, InverterMeasurements>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InverterMeasurements {
	pub power: Option<Measurements>,
	pub energy: Option<Measurements>,
	pub consumed_ac_power: Option<Measurements>,
	pub consumed_ac_energy: Option<Measurements>,
	pub voltage: Option<Measurements>,
	pub current: Option<Measurements>,
	pub frequency: Option<Measurements>,
}

#[derive(Debug, Deserialize)]
pub struct MeterTelemetry {
	pub period: Option<Period>,
	pub resolution: Option<Resolution>,
	pub meters: BTreeMap<String, MeterMeasurements>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeterMeasurements {
	pub production_energy: Option<Series>,
	pub production_power: Option<Series>,
	pub consumption_energy: Option<Series>,
	pub consumption_power: Option<Series>,
	pub import_energy: Option<Series>,
	pub import_power: Option<Series>,
	pub export_energy: Option<Series>,
	pub export_power: Option<Series>,
}

#[derive(Debug, Deserialize)]
pub struct StorageTelemetry {
	pub period: Option<Period>,
	pub resolution: Option<Resolution>,
	pub storage: BTreeMap<String, StorageMeasurements>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageMeasurements {
	pub charge_power: Option<Series>,
	pub discharge_power: Option<Series>,
	pub charge_energy: Option<Series>,
	pub discharge_energy: Option<Series>,
	pub remaining_energy: Option<Series>,
	pub state_of_energy: Option<Series>,
	pub ac_grid_charging_energy: Option<Series>,
}

#[derive(Debug, Deserialize)]
pub struct InverterStatus {
	pub period: Option<Period>,
	pub resolution: Option<Resolution>,
	pub inverters: BTreeMap<String, InverterStatusMetrics>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InverterStatusMetrics {
	pub power_limit: Option<Series>,
	pub operation_mode: Option<Series>,
	pub inverter_mode: Option<Series<String>>,
	pub temperature: Option<Series>,
}

#[derive(Debug, Deserialize)]
pub struct StorageStatus {
	pub period: Option<Period>,
	pub resolution: Option<Resolution>,
	pub storage: BTreeMap<String, StorageStatusMetrics>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageStatusMetrics {
	/// Opaque numeric device code.
	pub battery_state: Option<Series>,
	pub internal_temperature: Option<Series>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InverterLifetimeEnergy {
	pub serial_number: String,
	pub unit: String,
	pub lifetime_energy: Vec<Sample>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct InverterCounters {
	pub inverters: Vec<InverterLifetimeEnergy>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InverterLifetimeEnergySeries {
	pub period: Period,
	pub unit: String,
	pub resolution: Resolution,
	pub lifetime_energy: Vec<Sample>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MeterLifetimeEnergy {
	pub serial_number: String,
	pub unit: String,
	pub production_energy: Option<Vec<Sample>>,
	pub consumption_energy: Option<Vec<Sample>>,
	pub import_energy: Option<Vec<Sample>>,
	pub export_energy: Option<Vec<Sample>>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct MeterCounters {
	pub meters: Vec<MeterLifetimeEnergy>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageLifetimeEnergy {
	pub serial_number: String,
	pub unit: String,
	pub lifetime_energy_charged: Option<Vec<Sample>>,
	pub lifetime_energy_discharged: Option<Vec<Sample>>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct StorageCounters {
	pub batteries: Vec<StorageLifetimeEnergy>,
}
