use std::collections::VecDeque;
use std::convert::Infallible;
use std::sync::{Arc, Mutex};

use http_adapter::{HttpClientAdapter, Request, Response};
use http_adapter_reqwest::ReqwestAdapter;
use serde_json::{Value, json};
use solaredge::{
	Authorization, CallbackError, Client, Credentials, DateTimeRange, DeviceType, EnergyUnit, Error, MeterType, OAuthClient,
	Resolution, SiteEnergy, SitesList, TelemetryQuery,
};

#[derive(Clone, Default)]
struct RecordingAdapter {
	requests: Arc<Mutex<Vec<Request<Vec<u8>>>>>,
	responses: Arc<Mutex<VecDeque<Response<Vec<u8>>>>>,
}

impl RecordingAdapter {
	fn reply(&self, body: Value) {
		self
			.responses
			.lock()
			.unwrap()
			.push_back(Response::new(serde_json::to_vec(&body).unwrap()));
	}

	fn request(&self) -> Request<Vec<u8>> {
		self.requests.lock().unwrap().remove(0)
	}
}

#[async_trait::async_trait]
impl HttpClientAdapter for RecordingAdapter {
	type Error = Infallible;

	async fn execute(&self, request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, Self::Error> {
		self.requests.lock().unwrap().push(request);
		Ok(self.responses.lock().unwrap().pop_front().expect("missing fixture"))
	}
}

fn range() -> DateTimeRange {
	DateTimeRange {
		from: "2026-03-29T00:00:00+01:00[+01:00]".parse().unwrap(),
		to: "2026-03-30T00:00:00+02:00[+02:00]".parse().unwrap(),
	}
}

fn measurement(resolution: &str, values: Value) -> Value {
	json!({
		"period": {"from": "2026-03-29T00:00:00+01:00", "to": "2026-03-30T00:00:00+02:00"},
		"resolution": resolution,
		"unit": "WH",
		"values": values,
	})
}

#[tokio::test]
async fn fleet_pagination_and_header() {
	let adapter = RecordingAdapter::default();
	adapter.reply(json!({"sites":{"count":1,"site":[{"siteId":77,"peakPower":5.2}]}}));
	adapter.reply(json!({"sites":{"count":1,"site":[]}}));
	let client = Client::new_with_client(adapter.clone(), Credentials::FleetKey("fleet-key".into()));
	let params = SitesList {
		page: Some(1),
		sites_in_page: Some(1),
		city: Some("Den Haag"),
		..Default::default()
	};
	let page = client.sites_list(&params).await.unwrap();
	assert_eq!(page.count, 1);
	assert_eq!(page.sites[0].site_id, 77);
	let request = adapter.request();
	assert_eq!(
		request.uri(),
		"https://monitoringapi.solaredge.com/v2/sites?page=1&sites-in-page=1&city=Den+Haag"
	);
	assert_eq!(request.headers()["x-api-key"], "fleet-key");
	assert!(request.headers()["x-api-key"].is_sensitive());
	assert!(!request.headers().contains_key("authorization"));

	let page = client.sites_list(&SitesList { page: Some(2), ..params }).await.unwrap();
	assert!(page.sites.is_empty());
	assert_eq!(adapter.request().uri().query(), Some("page=2&sites-in-page=1&city=Den+Haag"));
}

#[tokio::test]
async fn energy_preserves_offsets_and_missing_samples() {
	let adapter = RecordingAdapter::default();
	adapter.reply(measurement(
		"DAY",
		json!([
			{"timestamp":"2026-03-29T00:00:00+01:00","value":0},
			{"timestamp":"2026-03-30T00:00:00+02:00","value":null}
		]),
	));
	let client = Client::new_with_client(adapter.clone(), Credentials::SiteBearer("access-token".into()));
	let energy = client
		.site_energy(
			77,
			&SiteEnergy {
				range: range(),
				resolution: Some(Resolution::Day),
				unit: Some(EnergyUnit::Wh),
			},
		)
		.await
		.unwrap();
	assert_eq!(energy.values[0].value, Some(0.0));
	assert_eq!(energy.values[1].value, None);
	assert_eq!(energy.period.from, range().from);
	assert_eq!(energy.period.to, range().to);
	assert_eq!(energy.period.from.offset().seconds(), 3600);
	assert_eq!(energy.period.to.offset().seconds(), 7200);

	let request = adapter.request();
	assert_eq!(request.uri().path(), "/v2/sites/77/energy");
	assert_eq!(request.headers()["authorization"], "Bearer access-token");
	assert!(!request.headers().contains_key("x-api-key"));
	let query = request.uri().query().unwrap();
	assert!(query.contains("from=2026-03-29T00%3A00%3A00%2B01%3A00"));
	assert!(query.contains("to=2026-03-30T00%3A00%3A00%2B02%3A00"));
	assert!(query.contains("resolution=DAY&unit=WH"));
	assert!(!query.contains("api_key"));
}

#[tokio::test]
async fn data_period_uses_local_dates_and_ignores_echoed_ranges() {
	let adapter = RecordingAdapter::default();
	adapter.reply(measurement("TOTAL", json!([])));
	adapter.reply(measurement(
		"TOTAL",
		json!([{"timestamp":"2026-03-29T00:00:00+01:00","value":null}]),
	));
	adapter.reply(measurement(
		"TOTAL",
		json!([{"timestamp":"2026-03-29T00:00:00+01:00","value":0}]),
	));
	let client = Client::new_with_client(adapter.clone(), Credentials::FleetKey("key".into()));
	assert!(client.site_data_period(77).await.unwrap().is_none());
	assert!(client.site_data_period(77).await.unwrap().is_none());
	let result = client.site_data_period(77).await.unwrap().unwrap();
	assert_eq!(result.start_date, jiff::civil::date(2026, 3, 29));
	assert_eq!(result.end_date, jiff::civil::date(2026, 3, 30));
	let request = adapter.request();
	let query = request.uri().query().unwrap();
	assert!(query.contains("from=2000-01-01T00%3A00%3A00Z") || query.contains("from=2000-01-01T00%3A00%3A00%2B00%3A00"));
	assert!(query.contains("resolution=TOTAL"));
}

#[tokio::test]
async fn typed_device_filters_and_telemetry() {
	let adapter = RecordingAdapter::default();
	adapter.reply(json!([{"type":"SENSOR","name":"Ambient","measurement":"AMBIENT"}]));
	adapter.reply(json!({"inverters":{"INV/1":{"energy":measurement("DAY", json!([]))}}}));
	adapter.reply(json!({"period":null,"resolution":null,"storage":{}}));
	adapter.reply(json!({"meters":[{"serialNumber":"M","unit":"WH","importEnergy":[]}]}));
	let client = Client::new_with_client(adapter.clone(), Credentials::FleetKey("key".into()));
	let devices = client
		.site_devices(77, &[DeviceType::Inverter, DeviceType::Sensor])
		.await
		.unwrap();
	assert_eq!(devices[0].measurement.as_deref(), Some("AMBIENT"));
	assert_eq!(adapter.request().uri().query(), Some("types=INVERTER&types=SENSOR"));
	let telemetry = client
		.inverter_telemetry(
			77,
			&["INV/1", "INV-2"],
			&TelemetryQuery {
				range: range(),
				resolution: Some(Resolution::Day),
			},
		)
		.await
		.unwrap();
	assert_eq!(telemetry.inverters["INV/1"].energy.as_ref().unwrap().unit, "WH");
	assert_eq!(
		adapter.request().uri().path(),
		"/v2/sites/77/inverters/INV%2F1,INV%2D2/telemetry"
	);
	let status = client.storage_status(77, &[], &range()).await.unwrap();
	assert!(status.storage.is_empty());
	assert_eq!(adapter.request().uri().path(), "/v2/sites/77/storage/status");
	let counters = client
		.meter_lifetime_energy(77, &[], &range(), &[MeterType::Import, MeterType::Export])
		.await
		.unwrap();
	assert_eq!(counters[0].serial_number, "M");
	assert!(adapter.request().uri().query().unwrap().contains("meters=IMPORT%2CEXPORT"));
}

#[tokio::test]
async fn live_power_flow_posts_and_surfaces_tier_and_quota_errors() {
	let adapter = RecordingAdapter::default();
	adapter.reply(json!({"status":"active","refreshRate":3}));
	for (status, body, retry) in [
		(
			403,
			json!({"title":"Forbidden","detail":"tier_insufficient","traceId":"trace-123"}),
			None,
		),
		(
			429,
			json!({"message":"API rate limit exceeded","request_id":"request-123"}),
			Some("12"),
		),
		(
			429,
			json!({"message":"Credit limit exceeded","request_id":"request-124"}),
			None,
		),
	] {
		let mut response = Response::builder().status(status);
		if let Some(retry) = retry {
			response = response.header("retry-after", retry);
		}
		adapter
			.responses
			.lock()
			.unwrap()
			.push_back(response.body(serde_json::to_vec(&body).unwrap()).unwrap());
	}
	let client = Client::new_with_client(adapter.clone(), Credentials::FleetKey("key".into()));
	assert_eq!(client.start_live_power_flow(77).await.unwrap().refresh_rate, 3);
	let request = adapter.request();
	assert_eq!(request.method(), "POST");
	assert_eq!(request.uri().path(), "/v2/sites/77/power-flow");
	let Error::Api(problem) = client.site_current_power_flow(77).await.unwrap_err() else {
		panic!("expected API error")
	};
	assert_eq!(problem.status, 403);
	assert_eq!(problem.request_id.as_deref(), Some("trace-123"));
	assert_eq!(problem.details.detail.as_deref(), Some("tier_insufficient"));

	let Error::Api(rate) = client.site_current_power_flow(77).await.unwrap_err() else {
		panic!("expected API error")
	};
	assert_eq!(rate.status, 429);
	assert_eq!(rate.request_id.as_deref(), Some("request-123"));
	assert_eq!(rate.retry_after.as_deref(), Some("12"));
	let Error::Api(credit) = client.site_current_power_flow(77).await.unwrap_err() else {
		panic!("expected API error")
	};
	assert_eq!(credit.status, 429);
	assert!(credit.retry_after.is_none());
}

#[tokio::test]
async fn validates_oauth_callback_and_exchanges_then_refreshes() {
	let adapter = RecordingAdapter::default();
	adapter.reply(json!({"access_token":"access","refresh_token":"refresh","token_type":"Bearer","expires_in":7200}));
	adapter.reply(json!({"access_token":"access-2","refresh_token":"refresh-2","token_type":"Bearer","expires_in":7200}));
	let oauth = OAuthClient::new_with_client(adapter.clone(), "client", "secret");
	let url = oauth.authorization_url("random+state");
	assert_eq!(
		url.as_str(),
		"https://connect.solaredge.com/authorize?client_id=client&external_id=random%2Bstate"
	);
	let query = "code=single%2Buse&site_id=77&external_id=random%2Bstate";
	assert!(matches!(
		Authorization::from_query(query, "other"),
		Err(CallbackError::StateMismatch)
	));
	assert!(matches!(
		Authorization::from_query("code=abc&site_id=77", "other"),
		Err(CallbackError::MissingParameters)
	));
	let authorization = Authorization::from_query(query, "random+state").unwrap();
	assert_eq!(authorization.site_id(), 77);
	let first = oauth.exchange_code(authorization).await.unwrap();
	assert_eq!(first.expires_after().as_secs(), 7200);
	let rotated = oauth.refresh(&first.refresh_token).await.unwrap();
	assert_eq!(rotated.refresh_token, "refresh-2");

	let request = adapter.request();
	assert_eq!(request.method(), "POST");
	assert_eq!(request.uri(), "https://monitoringapi.solaredge.com/v2/oauth2/token");
	assert_eq!(request.headers()["content-type"], "application/json");
	assert!(!request.headers().contains_key("authorization"));
	assert_eq!(
		serde_json::from_slice::<Value>(request.body()).unwrap(),
		json!({
			"grant_type":"authorization_code","code":"single+use","client_id":"client","client_secret":"secret"
		})
	);
	assert_eq!(
		serde_json::from_slice::<Value>(adapter.request().body()).unwrap(),
		json!({
			"grant_type":"refresh_token","refresh_token":"refresh","client_id":"client","client_secret":"secret"
		})
	);
}

#[tokio::test]
async fn oauth_errors_keep_response_secrets_out_of_debug() {
	let adapter = RecordingAdapter::default();
	adapter.responses.lock().unwrap().push_back(
		Response::builder()
			.status(400)
			.body(br#"{"detail":"echoed-secret"}"#.to_vec())
			.unwrap(),
	);
	let oauth = OAuthClient::new_with_client(adapter, "client", "secret");
	let Err(error) = oauth.refresh("refresh").await else {
		panic!("expected token error")
	};
	assert!(!format!("{error:?}").contains("echoed-secret"));
}

#[tokio::test]
#[ignore = "requires Site Access app credentials and a fresh homeowner consent callback"]
async fn live_site() {
	let oauth = OAuthClient::<ReqwestAdapter>::new(std::env::var("CLIENT_ID").unwrap(), std::env::var("CLIENT_SECRET").unwrap());
	let callback = Authorization::from_query(
		&std::env::var("SOLAREDGE_CALLBACK_QUERY").unwrap(),
		&std::env::var("SOLAREDGE_OAUTH_STATE").unwrap(),
	)
	.unwrap();
	let site_id = callback.site_id();
	let tokens = oauth.exchange_code(callback).await.unwrap();
	let mut client = Client::<ReqwestAdapter>::new(Credentials::SiteBearer(tokens.access_token));
	assert_eq!(client.site_details(site_id).await.unwrap().site.site_id, site_id);
	let rotated = oauth.refresh(&tokens.refresh_token).await.unwrap();
	client.set_credentials(Credentials::SiteBearer(rotated.access_token));
	assert_eq!(client.site_details(site_id).await.unwrap().site.site_id, site_id);
}

#[tokio::test]
#[ignore = "requires a Fleet Access key"]
async fn live_fleet() {
	let client = Client::<ReqwestAdapter>::new(Credentials::FleetKey(std::env::var("SOLAREDGE_FLEET_KEY").unwrap()));
	client
		.sites_list(&SitesList {
			sites_in_page: Some(1),
			..Default::default()
		})
		.await
		.unwrap();
}
