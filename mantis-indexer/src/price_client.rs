use std::collections::{HashMap, HashSet};
use reqwest::{Client, Url};
use serde::{Serialize, Deserialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PriceResult {
    pub symbol: String,
    pub price: f64,
    pub decimals: u64,
}

pub async fn get_price(smart_contract: String) -> Result<Option<PriceResult>, reqwest::Error> {
    //read api key from env var
    //todo
    let api_key = "mantis_sk_HLDwkry9dNhIpW7gOFWNt5ytc20GPPId8PmJGWYfmplE";
    let mut url = Url::parse("https://api.simplehash.com/api/v0/fungibles/assets").unwrap();

    //if it starts with 0x then it is eth
    let smart_contract = if smart_contract.starts_with("0x"){
        format!("ethereum.{}", smart_contract)
    }
    else{
        format!("solana.{}", smart_contract)
    };

    let mut query_params = HashMap::new();
    query_params.insert("fungible_ids", smart_contract.clone());
    query_params.insert("include_prices", "1".to_string());


    url.set_query(Some(&query_params.iter().map(|(k, v)| format!("{}={}", k, v)).collect::<Vec<_>>().join("&")));

    let client = Client::new();
    let resp = client.get(url)
        .header("X-API-KEY", api_key)
        .header("Accepts", "application/json")
        .send().await.expect("Failed to send request")
        .text().await?;

	log::debug!("Response from coinmarketcap: {:?}", resp);
	// log::warn!("Response from coinmarketcap: {:?}", resp);

    let parsed: Result<SimplehashPriceResp, _> = serde_json::from_str(&resp);

    if parsed.is_err() {
        log::warn!("Failed parsed response simplehash for address {}", smart_contract);
        log::warn!("Response: {:?}", resp);
        return Ok(None);
    }
    let parsed = parsed.unwrap();

    let high_precision_values: Vec<f64> = parsed
        .prices
        .iter()
        .filter_map(|price| price.value_usd_string_high_precision.parse::<f64>().ok())
        .collect();

    // If there are valid values, calculate the average
    if !high_precision_values.is_empty() {
        // let total: f64 = high_precision_values.iter().sum();
        // let avg = total / high_precision_values.len() as f64;
        let mut avg = get_avg(high_precision_values.clone(), 1.5, parsed.symbol.as_str());
        if avg.is_none() {
            avg = Some(high_precision_values[0]);
        }

        if avg.is_none() {
            log::warn!("Failed to calculate average for address {}", smart_contract);
            return Ok(None);
        }
        

        // return Ok(Some((avg, parsed.decimals)));
        return Ok(Some(PriceResult {
            price: avg.expect("Should never be None"),
            decimals: parsed.decimals,
            symbol: parsed.symbol,
        }));

        // Print the average value
    } else {
        log::warn!("No prices for address {}", smart_contract);
    }


    return Ok(None)
}

fn get_avg(prices: Vec<f64>, threshold: f64, name: &str) -> Option::<f64> {
    let mean: f64 = prices.iter().sum::<f64>() / prices.len() as f64;

    let variance: f64 = prices
        .iter()
        .map(|&price| (price - mean).powi(2))
        .sum::<f64>()
        / prices.len() as f64;

    let std_dev = variance.sqrt();

    let mut new_v: Vec::<f64>;

    if name == "KIRA" {
        new_v = prices.clone()
        .into_iter()
        .filter(|&price| (price - mean).abs() <= mean)
        .collect();
    }
    else{
        new_v = prices.clone()
        .into_iter()
        .filter(|&price| (price - mean).abs() <= threshold * std_dev)
        .collect();
    }

    // let new_v: Vec::<f64> = prices
    // .into_iter()
    // .filter(|&price| (price - mean).abs() <= mean)
    // .collect();

    if new_v.is_empty() {
        return None;
    }
    let avg = new_v.iter().sum::<f64>() / new_v.len() as f64;
    Some(avg)
}

/*
{
      "marketplace_id": "orca_whirlpool_10000",
      "marketplace_name": "Orca Whirlpool 1.00%",
      "value_usd_cents": 125,
      "value_usd_string": "1.25",
      "value_usd_string_high_precision": "1.2467301296"
    },

 */

 #[derive(Serialize, Deserialize, Debug)]
pub struct Prices{
    pub marketplace_id: String,
    pub marketplace_name: String,
    pub value_usd_cents: u64,
    pub value_usd_string: String,
    pub value_usd_string_high_precision: String
}

#[derive(Serialize, Deserialize, Debug)]
pub struct SimplehashPriceResp{
    pub decimals: u64,
    pub prices: Vec<Prices>,
    pub symbol: String,
}