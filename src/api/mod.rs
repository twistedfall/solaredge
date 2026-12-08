pub mod enums;
pub mod request;
pub mod response;

mod datetime {
	use jiff::fmt::temporal::Pieces;
	use jiff::{Timestamp, ZonedDateTime};
	use serde::{Deserialize, Deserializer, Serializer, de};

	pub fn serialize<S: Serializer>(value: &ZonedDateTime, serializer: S) -> Result<S::Ok, S::Error> {
		serializer.collect_str(&value.timestamp().display_with_offset(value.offset()))
	}

	pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<ZonedDateTime, D::Error> {
		parse(&String::deserialize(deserializer)?).map_err(de::Error::custom)
	}

	pub fn deserialize_optional<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<ZonedDateTime>, D::Error> {
		Option::<String>::deserialize(deserializer)?
			.map(|value| parse(&value))
			.transpose()
			.map_err(de::Error::custom)
	}

	fn parse(value: &str) -> Result<ZonedDateTime, &'static str> {
		let pieces = Pieces::parse(value).map_err(|_| "invalid ISO 8601 timestamp")?;
		let offset = pieces.to_numeric_offset().ok_or("timestamp requires an offset")?;
		let timestamp = value.parse::<Timestamp>().map_err(|_| "invalid ISO 8601 timestamp")?;
		Ok(timestamp.to_zoned_datetime(offset.to_time_zone()))
	}
}
