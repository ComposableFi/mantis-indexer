use std::collections::{HashMap, HashSet};
pub struct RemoteApiPriceClient {
    api_key: String,
    historical_price_data: HashMap<String, HashMap<u64, Option<f64>>>,
}

impl RemoteApiPriceClient {
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            historical_price_data: HashMap::new(),
        }
    }

    pub async fn get_historical_price(
        &mut self,
        symbol: String,
        timestamp_ms: u64,
    ) -> Result<Option<f64>, ()> {
        let timestamp_start = timestamp_ms - (timestamp_ms % 86400000);
        let timestamp_end = timestamp_start + 86400000;
        log::info!("Timestamp start: {:?}", timestamp_start);
        log::info!("Timestamp end: {:?}", timestamp_end);

        if let Some(cache) = self.historical_price_data.get(&symbol) {
            if let Some(price) = cache.get(&timestamp_start) {
                log::info!("Price from cache: {:?}", price);
                return Ok(*price);
            }
        }

        let price = price_from_cmc_data(
            &self.api_key,
            timestamp_start,
            timestamp_end,
            symbol.clone(),
        )
        .await;
        let Some(price) = price else {
            log::error!("Failed to fetch price from CMC for symbol: {:?}", symbol);
            let cache = self
                .historical_price_data
                .entry(symbol.clone())
                .or_insert(HashMap::new());
            cache.insert(timestamp_start, None);
            return Ok(None);
        };

        let cache = self
            .historical_price_data
            .entry(symbol.clone())
            .or_insert(HashMap::new());
        cache.insert(timestamp_start, Some(price));
        log::warn!("Price from Binance fetched: {:?}", price);
        Ok(Some(price))
    }
}
use reqwest::{Client, Url};
async fn fetch_cryptocurrency_data(
    api_key: &str,
    timestamp_start: u64,
    timestamp_end: u64,
    symbol: String,
) -> Result<String, reqwest::Error> {
    //price-performance-stats is not allowed for free plan
    // let mut url = Url::parse("https://pro-api.coinmarketcap.com/v2/cryptocurrency/price-performance-stats/latest").unwrap();
    //only quotes/latest is allowed for free plan
    // https://pro-api.coinmarketcap.com/v2/cryptocurrency/quotes/historical
    // let mut url = Url::parse("https://pro-api.coinmarketcap.com/v2/cryptocurrency/quotes/latest").unwrap();
    let mut url =
        Url::parse("https://pro-api.coinmarketcap.com/v2/cryptocurrency/quotes/historical")
            .unwrap();
    let mut url =
        Url::parse("https://pro-api.coinmarketcap.com/v2/cryptocurrency/quotes/latest").unwrap();

    let mut query_params = HashMap::new();
    // query_params.insert("symbol", "ETH".to_string());
    query_params.insert("symbol", symbol);
    // query_params.insert("count", "1".to_string());
    // query_params.insert("time_start", timestamp_start.to_string());
    // query_params.insert("time_end", timestamp_end.to_string());
    // query_params.insert("interval", "1d".to_string());

    url.set_query(Some(
        &query_params
            .iter()
            .map(|(k, v)| format!("{}={}", k, v))
            .collect::<Vec<_>>()
            .join("&"),
    ));

    let client = Client::new();
    let resp = client
        .get(url)
        .header("X-CMC_PRO_API_KEY", api_key)
        .header("Accepts", "application/json")
        .send()
        .await
        .expect("Failed to send request")
        .text()
        .await?;

    log::debug!("Response from coinmarketcap: {:?}", resp);

    Ok(resp)
}

async fn price_from_cmc_data(
    cmc_api_key: &str,
    timestamp_start: u64,
    timestamp_end: u64,
    symbol: String,
) -> Option<f64> {
    let str_cmc_data =
        fetch_cryptocurrency_data(cmc_api_key, timestamp_start, timestamp_end, symbol.clone())
            .await
            .unwrap();
    let data: serde_json::Value = serde_json::from_str(&str_cmc_data).unwrap();
    // data["data"]["ETH"][0]["quote"]["USD"]["price"].as_f64()
    // data["data"]["ETH"][0]["quotes"][0]["quote"]["USD"]["price"].as_f64()
    // data["data"][&symbol][0]["quotes"][0]["quote"]["USD"]["price"].as_f64()
    data["data"][&symbol][0]["quote"]["USD"]["price"].as_f64()
}
