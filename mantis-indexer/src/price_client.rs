use std::collections::{HashMap, HashSet};
use reqwest::{Client, Url};
use serde::{Serialize, Deserialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct PriceResult {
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
    
    let parsed: Result<SimplehashPriceResp, _> = serde_json::from_str(&resp);

    if parsed.is_err(){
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
        let total: f64 = high_precision_values.iter().sum();
        let avg = total / high_precision_values.len() as f64;

        // return Ok(Some((avg, parsed.decimals)));
        return Ok(Some(PriceResult {
            price: avg,
            decimals: parsed.decimals,
        }));

        // Print the average value
    } else {
        log::warn!("No prices for address {}", smart_contract);
    }

    
    return Ok(None)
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
}