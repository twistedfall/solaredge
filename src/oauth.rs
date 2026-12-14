//! SolarEdge Site Access authorization. The caller owns callback routing and token storage.

use std::fmt;
use std::time::Duration;

use http_adapter::HttpClientAdapter;
use http_adapter::http::Request;
use http_adapter::http::header::CONTENT_TYPE;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::client::BASE_URL;
use crate::{ApiError, Error};

/// Credentials of a Site Access application registered in the SolarEdge developer console.
pub struct OAuthClient<C> {
	client: C,
	client_id: String,
	client_secret: String,
}

/// A successful authorization callback for one site. The code is single-use.
pub struct Authorization {
	site_id: u64,
	code: String,
}

/// Errors returned while validating the callback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallbackError {
	MissingParameters,
	StateMismatch,
}

impl fmt::Display for CallbackError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(match self {
			Self::MissingParameters => "SolarEdge callback is missing a valid site, authorization code, or state",
			Self::StateMismatch => "SolarEdge callback state did not match",
		})
	}
}

impl std::error::Error for CallbackError {}

/// Keep this pair in secret storage. Each refresh replaces both tokens.
#[derive(Deserialize, Serialize)]
pub struct Tokens {
	pub access_token: String,
	pub refresh_token: String,
	pub expires_in: u64,
	pub token_type: String,
}

impl Tokens {
	pub fn expires_after(&self) -> Duration {
		Duration::from_secs(self.expires_in)
	}
}

impl Authorization {
	pub fn site_id(&self) -> u64 {
		self.site_id
	}

	/// Validate the callback against the pending, single-use state for this caller.
	/// Use only the query received on your registered redirect URI.
	pub fn from_query(query: &str, expected_state: &str) -> Result<Self, CallbackError> {
		#[derive(Deserialize)]
		struct Callback {
			site_id: u64,
			code: String,
			external_id: String,
		}
		let callback: Callback = serde_urlencoded::from_str(query).map_err(|_| CallbackError::MissingParameters)?;
		if callback.code.is_empty() || callback.site_id == 0 || callback.external_id.is_empty() {
			return Err(CallbackError::MissingParameters);
		}
		if callback.external_id != expected_state {
			return Err(CallbackError::StateMismatch);
		}
		Ok(Self {
			site_id: callback.site_id,
			code: callback.code,
		})
	}
}

#[derive(Serialize)]
#[serde(tag = "grant_type", rename_all = "snake_case")]
enum Grant<'a> {
	AuthorizationCode { code: &'a str },
	RefreshToken { refresh_token: &'a str },
}

impl<C: HttpClientAdapter> OAuthClient<C> {
	pub fn new(client_id: impl Into<String>, client_secret: impl Into<String>) -> Self
	where
		C: Default,
	{
		Self::new_with_client(C::default(), client_id, client_secret)
	}

	pub fn new_with_client(client: C, client_id: impl Into<String>, client_secret: impl Into<String>) -> Self {
		Self {
			client,
			client_id: client_id.into(),
			client_secret: client_secret.into(),
		}
	}

	/// Generate a fresh, unpredictable state per attempt and associate it with the
	/// initiating session. SolarEdge returns it as `external_id` on the registered
	/// callback URL. The developer console configures the scopes and redirect URI.
	pub fn authorization_url(&self, state: &str) -> Url {
		let mut url = Url::parse("https://connect.solaredge.com/authorize").expect("static URL");
		url.query_pairs_mut()
			.append_pair("client_id", &self.client_id)
			.append_pair("external_id", state);
		url
	}

	pub async fn exchange_code(&self, authorization: Authorization) -> Result<Tokens, Error<C::Error>> {
		self
			.token_request(Grant::AuthorizationCode {
				code: &authorization.code,
			})
			.await
	}

	/// Serialize refreshes for a given site in the caller and persist the returned
	/// pair together before using it. The provider invalidates the old refresh token.
	pub async fn refresh(&self, refresh_token: &str) -> Result<Tokens, Error<C::Error>> {
		self.token_request(Grant::RefreshToken { refresh_token }).await
	}

	async fn token_request(&self, grant: Grant<'_>) -> Result<Tokens, Error<C::Error>> {
		#[derive(Serialize)]
		struct TokenRequest<'a> {
			client_id: &'a str,
			client_secret: &'a str,
			#[serde(flatten)]
			grant: Grant<'a>,
		}
		let body = serde_json::to_vec(&TokenRequest {
			client_id: &self.client_id,
			client_secret: &self.client_secret,
			grant,
		})?;
		let request = Request::post(format!("{BASE_URL}oauth2/token"))
			.header(CONTENT_TYPE, "application/json")
			.body(body)?;
		let response = self.client.execute(request).await.map_err(Error::HttpRequest)?;
		if !response.status().is_success() {
			return Err(Error::Api(Box::new(ApiError::from_headers(&response))));
		}
		let tokens: Tokens = serde_json::from_slice(response.body()).map_err(|_| Error::InvalidTokenResponse)?;
		if tokens.access_token.is_empty() || tokens.refresh_token.is_empty() || !tokens.token_type.eq_ignore_ascii_case("bearer") {
			return Err(Error::InvalidTokenResponse);
		}
		Ok(tokens)
	}
}
