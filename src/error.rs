use std::fmt;

use http_adapter::Response;
use http_adapter::http::{StatusCode, header::RETRY_AFTER};
use serde::Deserialize;

#[derive(Debug)]
pub enum Error<E> {
	UrlEncode(serde_urlencoded::ser::Error),
	Request(http_adapter::http::Error),
	InvalidCredential,
	HttpRequest(E),
	Json(serde_json::Error),
	Api(Box<ApiError>),
	InvalidTokenResponse,
}

#[derive(Debug)]
pub struct ApiError {
	pub status: StatusCode,
	pub request_id: Option<String>,
	/// Raw Retry-After header, which may contain seconds or an HTTP date.
	pub retry_after: Option<String>,
	pub details: ErrorDetails,
	/// Original data API response body. OAuth responses are kept out of this field.
	pub body: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ErrorDetails {
	#[serde(rename = "type")]
	pub problem_type: Option<String>,
	pub title: Option<String>,
	pub detail: Option<String>,
	pub instance: Option<String>,
	pub message: Option<String>,
	pub error: Option<String>,
	pub error_description: Option<String>,
	#[serde(alias = "traceId")]
	pub request_id: Option<String>,
}

impl ApiError {
	pub(crate) fn from_response(response: &Response<Vec<u8>>) -> Self {
		let mut error = Self::from_headers(response);
		error.details = serde_json::from_slice(response.body()).unwrap_or_default();
		error.request_id = error.details.request_id.take().or(error.request_id);
		error.body = Some(String::from_utf8_lossy(response.body()).into_owned());
		error
	}

	pub(crate) fn from_headers(response: &Response<Vec<u8>>) -> Self {
		Self {
			status: response.status(),
			request_id: response
				.headers()
				.get("x-request-id")
				.and_then(|value| value.to_str().ok())
				.map(str::to_owned),
			retry_after: response
				.headers()
				.get(RETRY_AFTER)
				.and_then(|value| value.to_str().ok())
				.map(str::to_owned),
			details: ErrorDetails::default(),
			body: None,
		}
	}
}

impl<E: fmt::Display> fmt::Display for Error<E> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Self::UrlEncode(e) => write!(f, "Parameter encoding error: {e}"),
			Self::Request(e) => write!(f, "Request construction error: {e}"),
			Self::InvalidCredential => f.write_str("Invalid SolarEdge credential header"),
			Self::HttpRequest(e) => write!(f, "HTTP request error: {e}"),
			Self::Json(e) => write!(f, "JSON error: {e}"),
			Self::Api(e) => write!(f, "SolarEdge HTTP API error: {}", e.status),
			Self::InvalidTokenResponse => f.write_str("Invalid SolarEdge OAuth token response"),
		}
	}
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

impl<E> From<serde_urlencoded::ser::Error> for Error<E> {
	fn from(error: serde_urlencoded::ser::Error) -> Self {
		Self::UrlEncode(error)
	}
}

impl<E> From<http_adapter::http::Error> for Error<E> {
	fn from(error: http_adapter::http::Error) -> Self {
		Self::Request(error)
	}
}

impl<E> From<serde_json::Error> for Error<E> {
	fn from(error: serde_json::Error) -> Self {
		Self::Json(error)
	}
}
