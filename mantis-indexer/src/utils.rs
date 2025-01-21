use diesel::{pg::PgConnection, Connection};
use std::collections::{HashMap, HashSet};
// use dotenvy::dotenv;
use crate::models::{SelectSolanaEthIntents, SolanaEthIntents};
use crate::schema::solana_ethereum_intents::dsl::*;
use bridge_escrow::events::Event as ContractEvent;
use diesel::dsl::sql;
use diesel::prelude::*;
use diesel::sql_types::{Bool, Integer};
use serde::{Deserialize, Serialize};
use std::env;

/// Establishes connection with the database
pub fn establish_connection() -> PgConnection {
    // dotenv().ok();

    let database_url = env::var("MANTIS_EXPLORER").expect("MANTIS_EXPLORER must be set");
    PgConnection::establish(&database_url)
        .unwrap_or_else(|_| panic!("Error connecting to {}", database_url))
}

#[derive(PartialEq, Eq, Debug, Serialize, Deserialize, utoipa::ToSchema, Clone)]
pub enum PeriodEnum {
    All,
    OneDay,
    OneWeek,
    OneMonth,
}

#[derive(Debug, Clone)]
pub struct OnCancelIntentEvent {
    pub intent_id: String,
    pub tx_time: u64,
}

#[derive(Debug, Clone)]
pub enum ParsedEvent {
    OnCancelIntent(OnCancelIntentEvent),
}

#[derive(Debug, Clone)]
pub enum Event {
    Contract(ContractEvent),
    Parsed(ParsedEvent),
}

// Implementing conversion from `u8` to `PeriodEnum`
impl From<u8> for PeriodEnum {
    fn from(value: u8) -> Self {
        match value {
            0 => PeriodEnum::All,
            1 => PeriodEnum::OneDay,
            2 => PeriodEnum::OneWeek,
            3 => PeriodEnum::OneMonth,
            _ => panic!("Invalid value for PeriodEnum"), // Handle invalid value
        }
    }
}

// Implementing conversion from `PeriodEnum` to `u8`
impl Into<u8> for PeriodEnum {
    fn into(self) -> u8 {
        self as u8 // This works because we annotated the enum with `#[repr(u8)]`
    }
}

#[derive(PartialEq, Eq, Debug, Serialize, Deserialize, utoipa::ToSchema)]
pub enum ChainSearchEnum {
    Ethereum,
    Solana,
    All,
}

// Implementing conversion from `u8` to `ChainSearchEnum`
impl From<u8> for ChainSearchEnum {
    fn from(value: u8) -> Self {
        match value {
            0 => ChainSearchEnum::All,
            1 => ChainSearchEnum::Ethereum,
            2 => ChainSearchEnum::Solana,
            _ => panic!("Invalid value for ChainSearchEnum"), // Handle invalid value
        }
    }
}

// Implementing conversion from `ChainSearchEnum` to `u8`
impl Into<u8> for ChainSearchEnum {
    fn into(self) -> u8 {
        self as u8 // This works because we annotated the enum with `#[repr(u8)]`
    }
}

pub fn insert_cmc_symbol(
    smart_contract_address_params: String,
    cmc_symbol_params: String,
    connection: &mut PgConnection,
) -> Result<(), ()> {
    use crate::schema::cmc_symbols::dsl::cmc_symbols;
    let cmc_symbol = crate::models::CmcSymbols {
        smart_contract_address: smart_contract_address_params,
        cmc_symbol: cmc_symbol_params,
    };
    let result = diesel::insert_into(cmc_symbols)
        .values(&cmc_symbol)
        .execute(connection);
    if result.is_err() {
        return Err(());
    }
    return Ok(());
}

pub fn update_cmc_symbol(
    smart_contract_address_params: String,
    cmc_symbol_params: String,
    connection: &mut PgConnection,
) {
    use crate::schema::cmc_symbols::dsl::cmc_symbols;
    use crate::schema::cmc_symbols::dsl::*;
    let _ = diesel::update(
        cmc_symbols.filter(smart_contract_address.eq(smart_contract_address_params)),
    )
    .set(cmc_symbol.eq(cmc_symbol_params))
    .execute(connection);
}

pub fn delete_cmc_symbol(
    smart_contract_address_params: String,
    connection: &mut PgConnection,
) -> Result<(), ()> {
    use crate::schema::cmc_symbols::dsl::cmc_symbols;
    use crate::schema::cmc_symbols::dsl::*;
    let result = diesel::delete(
        cmc_symbols.filter(smart_contract_address.eq(smart_contract_address_params)),
    )
    .execute(connection);
    if result.is_err() {
        return Err(());
    }
    return Ok(());
}

pub fn select_all_cmc_symbols(
    connection: &mut PgConnection,
) -> Vec<crate::models::SelectableCmcSymbols> {
    use crate::schema::cmc_symbols::dsl::cmc_symbols;
    use crate::schema::cmc_symbols::dsl::*;
    let result = cmc_symbols
        .order(smart_contract_address.asc())
        .load::<crate::models::SelectableCmcSymbols>(connection)
        .expect("Error loading cmc_symbols");
    return result;
}

pub fn get_cmc_symbol_by_smart_contract_address(
    smart_contract_address_params: String,
    connection: &mut PgConnection,
) -> Option<String> {
    use crate::schema::cmc_symbols::dsl::cmc_symbols;
    use crate::schema::cmc_symbols::dsl::*;
    let result = cmc_symbols
        .filter(smart_contract_address.eq(smart_contract_address_params.clone()))
        .load::<crate::models::SelectableCmcSymbols>(connection);
    if result.is_err() {
        log::error!(
            "Error loading cmc_symbols from database for smart_contract_address: {:?}",
            smart_contract_address_params.clone()
        );
        return None;
    }
    let result = result.unwrap();
    if result.len() == 0 {
        log::warn!(
            "No cmc_symbol found for smart_contract_address: {:?}",
            smart_contract_address_params
        );
        return None;
    }
    return Some(result[0].cmc_symbol.clone());
}

pub fn get_eth_solana_intents(
    search_params: String,
    period_params: PeriodEnum,
    solved_since: Option<u64>,
    solved_period: Option<std::time::Duration>,
    timeout_period: Option<std::time::Duration>,
    chain_search_params: ChainSearchEnum,
    limit_params: u32,
    page_params: u32,
    is_solved_param: Option<bool>,
    is_cancelled_param: Option<bool>,
    is_timedout_param: Option<bool>,
    connection: &mut PgConnection,
) -> (Vec<SelectSolanaEthIntents>, i64) {
    use crate::schema::solana_ethereum_intents::dsl::solana_ethereum_intents;

    // Start building the query
    let mut query = solana_ethereum_intents.into_boxed(); // Use `into_boxed` for dynamic filtering

    // Filter out records where intent_id is empty
    query = query.filter(intent_id.ne(""));

    // Add search filters if `search_params` is not empty
    if !search_params.is_empty() {
        query = query.filter(
            intent_id
                .eq(&search_params)
                .or(user_in.eq(&search_params))
                .or(transaction_hash.eq(&search_params)),
        );
    }

    match chain_search_params {
        ChainSearchEnum::Ethereum => {
            query = query.filter(chain_id.eq(0));
        }
        ChainSearchEnum::Solana => {
            query = query.filter(chain_id.eq(1));
        }
        _ => {}
    }

    // Add is_solved filter if provided
    if let Some(solved) = is_solved_param {
        query = query.filter(is_solved.eq(solved));
    }

    // Add is_cancelled filter if provided
    if let Some(cancelled) = is_cancelled_param {
        query = query.filter(is_cancelled.eq(cancelled));
    }

    if let Some(period) = solved_period {
        let now = chrono::Utc::now();
        let since = now - period;

        query = query.filter(solved_timestamp_in_sec.gt(since.timestamp()));
    }

    if let Some(since) = solved_since {
        query = query.filter(solved_slot.ge(since as i64));
    }

    // Add timeout-related filters if is_timedout is provided
    if let Some(is_timed_out) = is_timedout_param {
        let current_timestamp = chrono::Utc::now().timestamp();
        if is_timed_out {
            // If checking for timed out intents
            use diesel::expression::BoxableExpression;

            let mut query_filter: Box<
                dyn BoxableExpression<solana_ethereum_intents, _, SqlType = Bool>,
            > = Box::new(timeout_timestamp_in_sec.le(current_timestamp));

            if let Some(timeout_period) = timeout_period {
                query_filter = Box::new(
                    query_filter.and(
                        sql::<Bool>(&format!(
                            "{current_timestamp} - timeout_timestamp_in_sec <= "
                        ))
                        .bind::<Integer, _>(timeout_period.as_secs() as i32),
                    ),
                );
            }
            query = query.filter(query_filter);
        } else {
            // If checking for non-timed out intents
            query = query.filter(timeout_timestamp_in_sec.gt(current_timestamp));
        }
    }

    //query the count of items in the database for pagination
    use diesel::dsl::count_star;

    let total_count_i64: i64 = query
        .select(count_star())
        .get_result(connection)
        .unwrap_or(0);

    /* __________________________________________________________________________ */
    //repeat the query to fetch the actual data. query type is not Clone or Copy. and to dynamic to use in a return fn statement to reuse the query. so copy past.

    // Start building the query
    let mut query = solana_ethereum_intents.into_boxed(); // Use `into_boxed` for dynamic filtering

    // Filter out records where intent_id is empty
    query = query.filter(intent_id.ne(""));

    // Add search filters if `search_params` is not empty
    if !search_params.is_empty() {
        query = query.filter(
            intent_id
                .eq(&search_params)
                .or(user_in.eq(&search_params))
                .or(transaction_hash.eq(&search_params)),
        );
    }

    match chain_search_params {
        ChainSearchEnum::Ethereum => {
            query = query.filter(chain_id.eq(0));
        }
        ChainSearchEnum::Solana => {
            query = query.filter(chain_id.eq(1));
        }
        _ => {}
    }

    // Add is_solved filter if provided
    if let Some(solved) = is_solved_param {
        query = query.filter(is_solved.eq(solved));
    }

    // Add is_cancelled filter if provided
    if let Some(cancelled) = is_cancelled_param {
        query = query.filter(is_cancelled.eq(cancelled));
    }

    if let Some(period) = solved_period {
        let now = chrono::Utc::now();
        let since = now - period;

        query = query.filter(solved_timestamp_in_sec.gt(since.timestamp()));
    }

    if let Some(since) = solved_since {
        query = query.filter(solved_slot.ge(since as i64));
    }

    // Add timeout-related filters if is_timedout is provided
    if let Some(is_timed_out) = is_timedout_param {
        // use diesel::sql_types::ops::Sub;
        let current_timestamp = chrono::Utc::now().timestamp();
        if is_timed_out {
            // If checking for timed out intents
            use diesel::expression::BoxableExpression;

            let mut query_filter: Box<
                dyn BoxableExpression<solana_ethereum_intents, _, SqlType = Bool>,
            > = Box::new(timeout_timestamp_in_sec.le(current_timestamp));

            if let Some(timeout_period) = timeout_period {
                query_filter = Box::new(
                    query_filter.and(
                        sql::<Bool>(&format!(
                            "{current_timestamp} - timeout_timestamp_in_sec <= "
                        ))
                        .bind::<Integer, _>(timeout_period.as_secs() as i32),
                    ),
                );
            }
            query = query.filter(query_filter);
        } else {
            // If checking for non-timed out intents
            query = query.filter(timeout_timestamp_in_sec.gt(current_timestamp));
        }
    }

    if period_params != PeriodEnum::All {
        let current_time = chrono::Utc::now().timestamp();
        let start_time = match period_params {
            PeriodEnum::OneDay => current_time - 24 * 60 * 60,
            PeriodEnum::OneWeek => current_time - 7 * 24 * 60 * 60,
            PeriodEnum::OneMonth => current_time - 30 * 24 * 60 * 60,
            _ => current_time,
        };
        query = query.filter(creation_timestamp_in_sec.ge(start_time));
    }

    let page_params = page_params.max(1);
    let offset_params = (page_params - 1) * limit_params;

    // Query the database
    let result = query
        .order(creation_timestamp_in_sec.desc())
        .offset(offset_params.into()) // Skip `n` rows
        .limit(limit_params.into()) // Fetch `x` rows
        .load::<SelectSolanaEthIntents>(connection) // Execute query
        .expect("Error loading solana_ethereum_intents");
    return (result, total_count_i64);
}

pub fn get_intents_for_dashboard(
    timestamp: i64,
    period_params: PeriodEnum,
    chain_search_params: ChainSearchEnum,
    solved_only: bool,
    connection: &mut PgConnection,
) -> Vec<SelectSolanaEthIntents> {
    let mut query = solana_ethereum_intents.into_boxed(); // Use `into_boxed` for dynamic filtering

    // Filter out records where intent_id is empty
    query = query.filter(intent_id.ne(""));

    if period_params != PeriodEnum::All {
        let start_time = match period_params {
            PeriodEnum::OneDay => timestamp - 24 * 60 * 60,
            PeriodEnum::OneWeek => timestamp - 7 * 24 * 60 * 60,
            PeriodEnum::OneMonth => timestamp - 30 * 24 * 60 * 60,
            _ => timestamp,
        };
        query = query.filter(creation_timestamp_in_sec.ge(start_time));
    }

    match chain_search_params {
        ChainSearchEnum::Ethereum => {
            query = query.filter(chain_id.eq(0));
        }
        ChainSearchEnum::Solana => {
            query = query.filter(chain_id.eq(1));
        }
        _ => {}
    }

    if solved_only {
        query = query.filter(is_solved.eq(true));
    }

    let result = query
        .order(creation_timestamp_in_sec.desc())
        .load::<SelectSolanaEthIntents>(connection) // Execute query
        .expect("Error loading solana_ethereum_intents");
    return result;
}

#[derive(Serialize, Deserialize, Debug, utoipa::ToSchema, Default)]
pub struct Stats {
    pub trades: u32,
    pub unique_addresses: u32,
    pub total_volume: f64,
    pub cross_chain_volume: f64,
    pub total_in: f64,
    pub total_out: f64,
    pub top_assets: HashMap<String, f64>,
    pub top_solvers: HashMap<String, f64>,
    // 0.1% fee from total in
    pub total_fees: f64,
}

#[derive(Serialize, Deserialize, Debug, utoipa::ToSchema, Default)]
pub struct StatsPoints {
    pub trades_points: Vec<u32>,
    pub total_volume_points: Vec<f64>,
    pub total_in_points: Vec<f64>,
    pub total_out_points: Vec<f64>,

    pub total_fee_points: Vec<f64>,

    pub min_timestamp: i64,
    pub current_timestamp_in_sec: i64,
}

use lazy_static::lazy_static;
use log::info;
use tokio::sync::Mutex;

// Assuming `crate::price_client::PriceResult` is already defined in your crate
lazy_static! {
    static ref TOKEN_PRICE: Mutex<HashMap<String, Option<crate::price_client::PriceResult>>> =
        Mutex::new(HashMap::new());
}

pub async fn stats(
    period_params: PeriodEnum,
    chain_search_params: ChainSearchEnum,
    solved_only: bool,
    connection: &mut PgConnection,
) -> Stats {
    let intents = get_intents_for_dashboard(
        chrono::Utc::now().timestamp(),
        period_params,
        chain_search_params,
        solved_only,
        connection,
    );
    let trades = intents.len();

    let unique_count = intents
        .iter()
        .map(|x| &x.user_in) // Extract references to user_in
        .collect::<HashSet<_>>() // Collect into a HashSet for uniqueness
        .len(); // Get the count of unique items

    let mut total_volume: f64 = 0.0;
    let mut total_in: f64 = 0.0;
    let mut total_out: f64 = 0.0;
    let mut top_assets = HashMap::new();
    let mut top_solvers = HashMap::new();

    // let mut token_price: HashMap<String, Option<crate::price_client::PriceResult>> = HashMap::new();

    let mut token_price = TOKEN_PRICE.lock().await;
    //let unique token in and token out
    for i in intents.iter() {
        if token_price.get(&i.token_in).is_none() {
            let price = crate::price_client::get_price(i.token_in.clone())
                .await
                .unwrap_or(None);
            info!("Price for token_in: {:?}", price);
            token_price.insert(i.token_in.clone(), price);
        }
        if token_price.get(&i.token_out).is_none() {
            let price = crate::price_client::get_price(i.token_out.clone())
                .await
                .unwrap_or(None);
            info!("Price for token_in: {:?}", price);
            token_price.insert(i.token_out.clone(), price);
        }
    }

    let mut cross_chain_volume: f64 = 0.0;
    for i in intents {
        //token in
        let token_in_price = token_price.get(&i.token_in).unwrap_or(&None);
        if token_in_price.is_none() {
            continue;
        }
        let mut token_in_price = token_in_price.clone().unwrap();
        if let Some(token_in_price_db) = i.price_token_in {
            if i.token_in == "JUPyiwrYJFskUPiHa7hkeR8VUtAeFoSYbKedZNsDvCN"
                && i.creation_timestamp_in_sec < 1733744836
            {
                //use that just fetched from service.
            } else if i.token_out == "8AS9yeGsAwvTs9gCDKMmB2MgX8NiSvv4uppH61yqpump"
                && i.creation_timestamp_in_sec < 1734185385
            {
                //use that just fetched from service.
            } else if i.token_out == "CefZxozhhxK88XPJoeWBczYSaBPd35tsKnziTH6Cpump"
                && i.creation_timestamp_in_sec < 1735822921
            {
                //use that just fetched from service.
            } else {
                token_in_price.price = token_in_price_db;
            }
        }

        //token out
        let token_out_price = token_price.get(&i.token_out).unwrap_or(&None);
        if token_out_price.is_none() {
            continue;
        }
        let mut token_out_price = token_out_price.clone().unwrap();
        if let Some(token_out_price_db) = i.price_token_out {
            if i.token_out == "JUPyiwrYJFskUPiHa7hkeR8VUtAeFoSYbKedZNsDvCN"
                && i.creation_timestamp_in_sec < 1733744836
            {
                //use that just fetched from service.
            } else if i.token_out == "8AS9yeGsAwvTs9gCDKMmB2MgX8NiSvv4uppH61yqpump"
                && i.creation_timestamp_in_sec < 1734185385
            {
                //use that just fetched from service.
            } else if i.token_out == "CefZxozhhxK88XPJoeWBczYSaBPd35tsKnziTH6Cpump"
                && i.creation_timestamp_in_sec < 1735822921
            {
                //use that just fetched from service.
            } else {
                token_out_price.price = token_out_price_db;
            }
        }

        // decimals 10 means 10^10
        let am_in = i.amount_in as f64 / 10_f64.powi(token_in_price.decimals as i32);
        let volume_in = am_in as f64 * token_in_price.price;
        total_in += volume_in;

        let am_out = i.amount_out as f64 / 10_f64.powi(token_out_price.decimals as i32);
        let volume_out = am_out as f64 * token_out_price.price;
        total_out += volume_out;

        total_volume += volume_in + volume_out;

        let top_in = top_assets.entry(i.token_in.clone()).or_insert(0.0);
        *top_in += volume_in;

        let top_out = top_assets.entry(i.token_out.clone()).or_insert(0.0);
        *top_out += volume_out;

        if !i.single_domain {
            cross_chain_volume += volume_in + volume_out;
        }

        if !i.winner_solver.is_empty() {
            let top_solver = top_solvers.entry(i.winner_solver.clone()).or_insert(0.0);
            *top_solver += volume_in + volume_out;
        }
    }

    Stats {
        trades: trades as u32,
        unique_addresses: unique_count as u32,
        total_volume,
        cross_chain_volume,
        total_in,
        total_out,
        top_assets,
        top_solvers,
        total_fees: total_in * 0.001,
    }
}

pub async fn stats_points(
    period_params: PeriodEnum,
    chain_search_params: ChainSearchEnum,
    solved_only: bool,
    connection: &mut PgConnection,
) -> StatsPoints {
    let intents: Vec<SelectSolanaEthIntents> = get_intents_for_dashboard(
        chrono::Utc::now().timestamp(),
        period_params.clone(),
        chain_search_params,
        solved_only,
        connection,
    );

    if intents.len() == 0 {
        return StatsPoints::default();
    }

    let min_timestamp: i64 = intents
        .iter()
        .filter(|intent| intent.creation_timestamp_in_sec > 0) // Filter out invalid timestamps
        .map(|intent| intent.creation_timestamp_in_sec)
        .min()
        .unwrap_or_default();
    let current_timestamp_in_sec = chrono::Utc::now().timestamp();

    let diff = current_timestamp_in_sec - min_timestamp;

    let time_interval = diff / 12;

    let mut trades_points = vec![];
    let mut total_volume_points = vec![];
    let mut total_in_points = vec![];
    let mut total_out_points = vec![];
    let mut total_fee_points = vec![];

    for i in 1..=12 {
        let start = min_timestamp + (i - 1) * time_interval;
        let end = min_timestamp + i * time_interval;
        let this_intents = intents
            .iter()
            .filter(|intent| {
                intent.creation_timestamp_in_sec >= start && intent.creation_timestamp_in_sec < end
            })
            .collect::<Vec<_>>();
        trades_points.push(this_intents.len() as u32);

        let mut total_volume: f64 = 0.0;
        let mut total_in: f64 = 0.0;
        let mut total_out: f64 = 0.0;
        let mut top_assets = HashMap::new();
        let mut top_solvers = HashMap::new();
        let _ = get_intents_data_ref(
            this_intents,
            &mut total_volume,
            &mut total_in,
            &mut total_out,
            &mut top_assets,
            &mut top_solvers,
        )
        .await;
        total_volume_points.push(total_volume);
        total_in_points.push(total_in);
        total_out_points.push(total_out);

        //get 0.1% fee from total in
        let total_fee = total_in * 0.001;
        total_fee_points.push(total_fee);
    }

    StatsPoints {
        trades_points,
        total_volume_points,
        total_in_points,
        total_out_points,
        total_fee_points,
        min_timestamp,
        current_timestamp_in_sec,
    }
}

async fn get_intents_data(
    intents: Vec<SelectSolanaEthIntents>,
    total_volume: &mut f64,
    total_in: &mut f64,
    total_out: &mut f64,
    top_assets: &mut HashMap<String, f64>,
    top_solvers: &mut HashMap<String, f64>,
) -> f64 {
    let mut token_price = TOKEN_PRICE.lock().await;
    //let unique token in and token out
    for i in intents.iter() {
        if token_price.get(&i.token_in).is_none() {
            let price = crate::price_client::get_price(i.token_in.clone())
                .await
                .unwrap_or(None);
            info!("Price for token_in: {:?}", price);
            token_price.insert(i.token_in.clone(), price);
        }
        if token_price.get(&i.token_out).is_none() {
            let price = crate::price_client::get_price(i.token_out.clone())
                .await
                .unwrap_or(None);
            info!("Price for token_in: {:?}", price);
            token_price.insert(i.token_out.clone(), price);
        }
    }

    let mut cross_chain_volume: f64 = 0.0;
    for i in intents {
        //token in
        let token_in_price = token_price.get(&i.token_in).unwrap_or(&None);
        if token_in_price.is_none() {
            continue;
        }
        let mut token_in_price = token_in_price.clone().unwrap();
        if let Some(token_in_price_db) = i.price_token_in {
            if i.token_in == "JUPyiwrYJFskUPiHa7hkeR8VUtAeFoSYbKedZNsDvCN"
                && i.creation_timestamp_in_sec < 1733744836
            {
                //use that just fetched from service.
            } else if i.token_out == "8AS9yeGsAwvTs9gCDKMmB2MgX8NiSvv4uppH61yqpump"
                && i.creation_timestamp_in_sec < 1734185385
            {
                //use that just fetched from service.
            } else if i.token_out == "CefZxozhhxK88XPJoeWBczYSaBPd35tsKnziTH6Cpump"
                && i.creation_timestamp_in_sec < 1735822921
            {
                //use that just fetched from service.
            } else {
                token_in_price.price = token_in_price_db;
            }
        }

        //token out
        let token_out_price = token_price.get(&i.token_out).unwrap_or(&None);
        if token_out_price.is_none() {
            continue;
        }
        let mut token_out_price = token_out_price.clone().unwrap();
        if let Some(token_out_price_db) = i.price_token_out {
            if i.token_out == "JUPyiwrYJFskUPiHa7hkeR8VUtAeFoSYbKedZNsDvCN"
                && i.creation_timestamp_in_sec < 1733744836
            {
                //use that just fetched from service.
            } else if i.token_out == "8AS9yeGsAwvTs9gCDKMmB2MgX8NiSvv4uppH61yqpump"
                && i.creation_timestamp_in_sec < 1734185385
            {
                //use that just fetched from service.
            } else if i.token_out == "CefZxozhhxK88XPJoeWBczYSaBPd35tsKnziTH6Cpump"
                && i.creation_timestamp_in_sec < 1735822921
            {
                //use that just fetched from service.
            } else {
                token_out_price.price = token_out_price_db;
            }
        }

        // decimals 10 means 10^10
        let am_in = i.amount_in as f64 / 10_f64.powi(token_in_price.decimals as i32);
        let volume_in = am_in as f64 * token_in_price.price;
        *total_in += volume_in;

        let am_out = i.amount_out as f64 / 10_f64.powi(token_out_price.decimals as i32);
        let volume_out = am_out as f64 * token_out_price.price;
        *total_out += volume_out;

        *total_volume += volume_in + volume_out;

        let top_in = top_assets.entry(i.token_in.clone()).or_insert(0.0);
        *top_in += volume_in;

        let top_out = top_assets.entry(i.token_out.clone()).or_insert(0.0);
        *top_out += volume_out;

        if !i.single_domain {
            cross_chain_volume += volume_in + volume_out;
        }

        if !i.winner_solver.is_empty() {
            let top_solver = top_solvers.entry(i.winner_solver.clone()).or_insert(0.0);
            *top_solver += volume_in + volume_out;
        }
    }
    cross_chain_volume
}

async fn get_intents_data_ref(
    intents: Vec<&SelectSolanaEthIntents>,
    total_volume: &mut f64,
    total_in: &mut f64,
    total_out: &mut f64,
    top_assets: &mut HashMap<String, f64>,
    top_solvers: &mut HashMap<String, f64>,
) -> f64 {
    let mut token_price = TOKEN_PRICE.lock().await;
    //let unique token in and token out
    for i in intents.iter() {
        if token_price.get(&i.token_in).is_none() {
            let price = crate::price_client::get_price(i.token_in.clone())
                .await
                .unwrap_or(None);
            info!("Price for token_in: {:?}", price);
            token_price.insert(i.token_in.clone(), price);
        }
        if token_price.get(&i.token_out).is_none() {
            let price = crate::price_client::get_price(i.token_out.clone())
                .await
                .unwrap_or(None);
            info!("Price for token_in: {:?}", price);
            token_price.insert(i.token_out.clone(), price);
        }
    }

    let mut cross_chain_volume: f64 = 0.0;
    for i in intents {
        //token in
        let token_in_price = token_price.get(&i.token_in).unwrap_or(&None);
        if token_in_price.is_none() {
            continue;
        }
        let mut token_in_price = token_in_price.clone().unwrap();
        if let Some(token_in_price_db) = i.price_token_in {
            if i.token_in == "JUPyiwrYJFskUPiHa7hkeR8VUtAeFoSYbKedZNsDvCN"
                && i.creation_timestamp_in_sec < 1733744836
            {
                //use that just fetched from service.
            } else if i.token_out == "8AS9yeGsAwvTs9gCDKMmB2MgX8NiSvv4uppH61yqpump"
                && i.creation_timestamp_in_sec < 1734185385
            {
                //use that just fetched from service.
            } else if i.token_out == "CefZxozhhxK88XPJoeWBczYSaBPd35tsKnziTH6Cpump"
                && i.creation_timestamp_in_sec < 1735822921
            {
                //use that just fetched from service.
            } else {
                token_in_price.price = token_in_price_db;
            }
        }

        //token out
        let token_out_price = token_price.get(&i.token_out).unwrap_or(&None);
        if token_out_price.is_none() {
            continue;
        }
        let mut token_out_price = token_out_price.clone().unwrap();
        if let Some(token_out_price_db) = i.price_token_out {
            if i.token_out == "JUPyiwrYJFskUPiHa7hkeR8VUtAeFoSYbKedZNsDvCN"
                && i.creation_timestamp_in_sec < 1733744836
            {
                //use that just fetched from service.
            } else if i.token_out == "8AS9yeGsAwvTs9gCDKMmB2MgX8NiSvv4uppH61yqpump"
                && i.creation_timestamp_in_sec < 1734185385
            {
                //use that just fetched from service.
            } else if i.token_out == "CefZxozhhxK88XPJoeWBczYSaBPd35tsKnziTH6Cpump"
                && i.creation_timestamp_in_sec < 1735822921
            {
                //use that just fetched from service.
            } else {
                token_out_price.price = token_out_price_db;
            }
        }

        // decimals 10 means 10^10
        let am_in = i.amount_in as f64 / 10_f64.powi(token_in_price.decimals as i32);
        let volume_in = am_in as f64 * token_in_price.price;
        *total_in += volume_in;

        let am_out = i.amount_out as f64 / 10_f64.powi(token_out_price.decimals as i32);
        let volume_out = am_out as f64 * token_out_price.price;
        *total_out += volume_out;

        *total_volume += volume_in + volume_out;

        let top_in = top_assets.entry(i.token_in.clone()).or_insert(0.0);
        *top_in += volume_in;

        let top_out = top_assets.entry(i.token_out.clone()).or_insert(0.0);
        *top_out += volume_out;

        if !i.single_domain {
            cross_chain_volume += volume_in + volume_out;
        }

        if !i.winner_solver.is_empty() {
            let top_solver = top_solvers.entry(i.winner_solver.clone()).or_insert(0.0);
            *top_solver += volume_in + volume_out;
        }
    }
    cross_chain_volume
}

#[derive(Serialize, Deserialize, Debug, utoipa::ToSchema)]
pub struct Volume {
    assets: HashMap<String, i64>,
}

pub async fn volume(
    timestamp: Option<i64>,
    period_params: PeriodEnum,
    chain_search_params: ChainSearchEnum,
    solved_only: bool,
    connection: &mut PgConnection,
) -> Volume {
    fn get_fullname(s: &String) -> Option<(String, ChainSearchEnum)> {
        if s.starts_with("0x") && s.len() == 42 {
            Some((format!("ethereum:{}", s), ChainSearchEnum::Ethereum))
        } else if s.len() > 42 {
            Some((format!("solana:{}", s), ChainSearchEnum::Solana))
        } else {
            None
        }
    }

    let timestamp = timestamp.unwrap_or(chrono::Utc::now().timestamp());

    let intents = get_intents_for_dashboard(
        timestamp,
        period_params,
        ChainSearchEnum::All,
        solved_only,
        connection,
    );

    let mut assets = HashMap::<String, i64>::new();

    for intent in intents
        .iter()
        .filter(|i| i.creation_timestamp_in_sec <= timestamp)
    {
        if let Some((tin, cin)) = get_fullname(&intent.token_in) {
            if cin == chain_search_params {
                let ain = intent.amount_in;

                assets
                    .entry(tin)
                    .and_modify(|val| *val += ain)
                    .or_insert(ain);
            }
        }

        if let Some((tout, cout)) = get_fullname(&intent.token_out) {
            if cout == chain_search_params {
                let aout = intent.amount_out;

                assets
                    .entry(tout)
                    .and_modify(|val| *val += aout)
                    .or_insert(aout);
            }
        }
    }

    Volume { assets }
}

pub fn get_intent_by_intent_id_or_tx_hash(
    intent_id_or_tx_hash_params: String,
    connection: &mut PgConnection,
) -> Vec<SelectSolanaEthIntents> {
    use crate::schema::solana_ethereum_intents::dsl::solana_ethereum_intents;
    let result = solana_ethereum_intents
        .filter(
            intent_id
                .ilike(&intent_id_or_tx_hash_params)
                .or(transaction_hash.ilike(&intent_id_or_tx_hash_params)),
        )
        .load::<SelectSolanaEthIntents>(connection)
        .expect("Error loading solana_ethereum_intents");
    return result;
}

pub fn store_eth_event(event: SolanaEthIntents, connection: &mut PgConnection) {
    use crate::schema::solana_ethereum_intents::dsl::solana_ethereum_intents;
    let result = diesel::insert_into(solana_ethereum_intents)
        .values(&event)
        .execute(connection);
    if result.is_err() {
        info!("Error storing solana_ethereum_intents: {:?}", result);
        log::error!("Error storing solana_ethereum_intents: {:?}", result);
    }
}

pub fn store_eth_event_cross_chain_msg_solver(
    intent_id_params: String,
    winner_solver_params: String,
    token_params: String,
    user_params: String,
    amount_params: i64,
    connection: &mut PgConnection,
) {
    use crate::schema::solana_ethereum_intents::dsl::solana_ethereum_intents;
    use crate::schema::solana_ethereum_intents::dsl::*;
    let current_time = chrono::Utc::now().timestamp();
    let _ = diesel::update(solana_ethereum_intents.filter(intent_id.eq(intent_id_params)))
        .set((
            winner_solver.eq(winner_solver_params.clone()),
            is_solved.eq(true),
            single_domain.eq(false),
            solved_timestamp_in_sec.eq(current_time),
            solver_transfer_data_winner_solver.eq(winner_solver_params),
            solver_transfer_data_token.eq(token_params),
            solver_transfer_data_user.eq(user_params),
            solver_transfer_data_amount.eq(amount_params),
        ))
        .execute(connection);
}

//this is basicly cancel intent
pub fn store_eth_event_cross_chain_msg_user(
    // event: IntentStoreEthereumEvents,
    intent_id_params: String,
    connection: &mut PgConnection,
) {
    use crate::schema::solana_ethereum_intents::dsl::solana_ethereum_intents;
    use crate::schema::solana_ethereum_intents::dsl::*;
    let _ = diesel::update(solana_ethereum_intents.filter(intent_id.eq(intent_id_params)))
        .set((is_cancelled.eq(true),))
        .execute(connection);
}

pub fn update_eth_event(
    // event: IntentStoreEthereumEvents,
    intent_id_params: String,
    user_in_params: String,
    user_out_params: String,
    token_in_params: String,
    amount_in_params: i64,
    token_out_params: String,
    amount_out_params: i64,
    winner_solver_params: String,
    connection: &mut PgConnection,
) {
    use crate::schema::solana_ethereum_intents::dsl::solana_ethereum_intents;
    use crate::schema::solana_ethereum_intents::dsl::*;
    let _ = diesel::update(solana_ethereum_intents.filter(intent_id.eq(intent_id_params)))
        .set((
            user_in.eq(user_in_params),
            user_out.eq(user_out_params),
            token_in.eq(token_in_params),
            amount_in.eq(amount_in_params),
            token_out.eq(token_out_params),
            amount_out.eq(amount_out_params),
            winner_solver.eq(winner_solver_params),
            is_solved.eq(true),
            solved_timestamp_in_sec.eq(chrono::Utc::now().timestamp()),
        ))
        .execute(connection);
}

pub fn update_eth_event_send_funds_to_user_event(
    // event: IntentStoreEthereumEvents,
    intent_id_params: String,
    winner_solver_params: String,
    connection: &mut PgConnection,
) {
    use crate::schema::solana_ethereum_intents::dsl::solana_ethereum_intents;
    use crate::schema::solana_ethereum_intents::dsl::*;
    let current_time = chrono::Utc::now().timestamp();
    let _ = diesel::update(solana_ethereum_intents.filter(intent_id.eq(intent_id_params)))
        .set((
            winner_solver.eq(winner_solver_params),
            is_solved.eq(true),
            single_domain.eq(true),
            solved_timestamp_in_sec.eq(current_time),
        ))
        .execute(connection);
}

pub fn update_eth_event_send_funds_to_user_event_cross_chain(
    // event: IntentStoreEthereumEvents,
    intent_id_params: String,
    // winner_solver_params: String,
    connection: &mut PgConnection,
) {
    use crate::schema::solana_ethereum_intents::dsl::solana_ethereum_intents;
    use crate::schema::solana_ethereum_intents::dsl::*;
    let current_time = chrono::Utc::now().timestamp();
    let _ = diesel::update(solana_ethereum_intents.filter(intent_id.eq(intent_id_params)))
        .set((
            // winner_solver.eq(winner_solver_params),
            is_solved.eq(true),
            single_domain.eq(true),
            solved_timestamp_in_sec.eq(current_time),
        ))
        .execute(connection);
}

pub async fn store_solana_events(
    slot: u64,
    events: Vec<Event>,
    connection: &mut PgConnection,
    transaction_hash_params: &str,
) {
    for i in events {
        info!("{:?}", i);
        match i {
            Event::Contract(ContractEvent::OnTimeout(e)) => {
                let timeout_event = crate::models::OnTimeoutSolanaEvents {
                    intent_id: e.intent_id.clone(),
                    token_mint: e.token_mint,
                    amount: e.amount as i64,
                    transaction_hash: transaction_hash_params.to_string(),
                };
                use crate::schema::on_timeout_solana_events::dsl::on_timeout_solana_events;
                let result = diesel::insert_into(on_timeout_solana_events)
                    .values(&timeout_event)
                    .execute(connection);
                info!("OnTimeout intent_id: {:?}", e.intent_id);
                log::warn!("OnTimeout: {:?}", result);
                info!("OnTimeout: {:?}", result);
                if result.is_err() {
                    info!("OnTimeout: {:?}", result);
                    log::error!("OnTimeout: {:?}", result);
                }
            }
            Event::Contract(ContractEvent::UpdateAuctionData(e)) => {
                let e2 = e.clone();
                let update_auction_data = crate::models::UpdateAuctionDataSolanaEvents {
                    intent_id: e.intent_id,
                    amount_out: e.amount_out,
                    winner_solver: e.winner_solver,
                    transaction_hash: transaction_hash_params.to_string(),
                };
                use crate::schema::update_auction_data_solana_events::dsl::update_auction_data_solana_events;
                let result = diesel::insert_into(update_auction_data_solana_events)
                    .values(&update_auction_data)
                    .execute(connection);
                log::warn!("UpdateAuctionData: {:?}", result);
                info!("UpdateAuctionData: {:?}", result);
                if result.is_err() {
                    info!("UpdateAuctionData: {:?}", result);
                    log::error!("UpdateAuctionData: {:?}", result);
                }
                let e = e2;

                let amount_out_var: i64 = e.amount_out.parse::<i64>().unwrap_or(0);
                use crate::schema::solana_ethereum_intents::dsl::solana_ethereum_intents;
                let result =
                    diesel::update(solana_ethereum_intents.filter(intent_id.eq(e.intent_id)))
                        .set((
                            amount_out.eq(amount_out_var),
                            winner_solver.eq(e.winner_solver),
                        ))
                        .execute(connection);
                log::warn!("UpdateAuctionData: {:?}", result);
                info!("UpdateAuctionData: {:?}", result);
                if result.is_err() {
                    info!("UpdateAuctionData: {:?}", result);
                    log::error!("UpdateAuctionData: {:?}", result);
                }
            }
            Event::Contract(ContractEvent::SendFundsToUser(e)) => {
                let e2 = e.clone();
                let send_funds_to_user_solana_data = crate::models::SendFundsToUserSolanaEvents {
                    intent_id: e.intent.intent_id,
                    user_in: e.intent.user_in.to_string(),
                    user_out: e.intent.user_out,
                    token_in: e.intent.token_in.to_string(),
                    amount_in: e.intent.amount_in as i64,
                    token_out: e.intent.token_out.to_string(),
                    amount_out: e.intent.amount_out,
                    winner_solver: e.intent.winner_solver,
                    creation_timestamp_in_sec: e.intent.creation_timestamp_in_sec as i64,
                    timeout_timestamp_in_sec: e.intent.timeout_timestamp_in_sec as i64,
                    single_domain: e.intent.single_domain,
                    transaction_hash: transaction_hash_params.to_string(),
                };
                use crate::schema::send_funds_to_user_solana_events::dsl::send_funds_to_user_solana_events;
                let result = diesel::insert_into(send_funds_to_user_solana_events)
                    .values(&send_funds_to_user_solana_data)
                    .execute(connection);

                log::warn!("SendFundsToUser: {:?}", result);
                info!("SendFundsToUser: {:?}", result);
                if result.is_err() {
                    info!("SendFundsToUser: {:?}", result);
                    log::error!("SendFundsToUser: {:?}", result);
                }

                let e = e2;

                use crate::schema::solana_ethereum_intents::dsl::solana_ethereum_intents;
                //parse into u64
                let amount_out_var: i64 = e.intent.amount_out.parse::<i64>().unwrap_or(0);
                // let symbol_in = get_cmc_symbol_by_smart_contract_address(e.intent.token_in.to_string(), connection);
                // let symbol_out = get_cmc_symbol_by_smart_contract_address(e.intent.token_out.to_string(), connection);
                let token_in_price = crate::price_client::get_price(e.intent.token_in.to_string())
                    .await
                    .unwrap_or(None);
                let token_in_price = match token_in_price {
                    Some(x) => Some(x.price),
                    None => None,
                };
                let token_out_price =
                    crate::price_client::get_price(e.intent.token_out.to_string())
                        .await
                        .unwrap_or(None);
                let token_out_price = match token_out_price {
                    Some(x) => Some(x.price),
                    None => None,
                };
                let current_time = chrono::Utc::now().timestamp();
                // crate::price_client::
                let solana_intents_item = crate::models::SolanaEthIntents {
                    intent_id: e.intent.intent_id.clone(),
                    user_in: e.intent.user_in.to_string(),
                    user_out: e.intent.user_out,
                    token_in: e.intent.token_in.to_string(),
                    price_token_in: token_in_price,
                    amount_in: e.intent.amount_in as i64,
                    token_out: e.intent.token_out.to_string(),
                    price_token_out: token_out_price,
                    amount_out: amount_out_var,
                    winner_solver: e.intent.winner_solver,
                    creation_timestamp_in_sec: e.intent.creation_timestamp_in_sec as i64,
                    timeout_timestamp_in_sec: e.intent.timeout_timestamp_in_sec as i64,
                    single_domain: e.intent.single_domain,
                    transaction_hash: transaction_hash_params.to_string(),
                    is_cancelled: false,
                    is_solved: true,
                    cancelled_timestamp_in_sec: None,
                    solved_timestamp_in_sec: Some(current_time),
                    solver_transfer_data_winner_solver: None,
                    solver_transfer_data_token: None,
                    solver_transfer_data_user: None,
                    solver_transfer_data_amount: None,
                    chain_id: 1, //0 for ethereum, 1 for solana
                    creation_slot: None,
                    timeout_slot: None,
                    cancelled_slot: None,
                    solved_slot: Some(slot as i64),
                };
                let result = diesel::insert_into(solana_ethereum_intents)
                    .values(solana_intents_item)
                    .execute(connection);
                log::warn!("Solana Eth Intent table: {:?}", e.intent.intent_id.clone());
                info!("Solana Eth Intent table: {:?}", e.intent.intent_id);
                if result.is_err() {
                    info!("Solana Eth Intent table: {:?}", e.intent.intent_id.clone());
                    log::error!("Solana Eth Intent table: {:?}", e.intent.intent_id.clone());
                    log::error!("Solana Eth Intent table: {:?}", result);
                }

                let result = diesel::update(
                    solana_ethereum_intents.filter(intent_id.eq(e.intent.intent_id)),
                )
                .set((
                    is_solved.eq(true),
                    solved_timestamp_in_sec.eq(current_time),
                    solved_slot.eq(slot as i64),
                ))
                .execute(connection);
                log::warn!("SendFundsToUser: {:?}", result);
                info!("SendFundsToUser: {:?}", result);
                if result.is_err() {
                    info!("SendFundsToUser: {:?}", result);
                    log::error!("SendFundsToUser: {:?}", result);
                }
            }
            Event::Contract(ContractEvent::StoreIntent(e)) => {
                let e2 = e.clone();
                let store_intent_solana_data = crate::models::IntentStoreSolanaEvents {
                    intent_id: e.intent.intent_id.clone(),
                    user_in: e.intent.user_in.to_string(),
                    user_out: e.intent.user_out,
                    token_in: e.intent.token_in.to_string(),
                    amount_in: e.intent.amount_in as i64,
                    token_out: e.intent.token_out.to_string(),
                    amount_out: e.intent.amount_out,
                    winner_solver: e.intent.winner_solver,
                    creation_timestamp_in_sec: e.intent.creation_timestamp_in_sec as i64,
                    timeout_timestamp_in_sec: e.intent.timeout_timestamp_in_sec as i64,
                    single_domain: e.intent.single_domain,
                    transaction_hash: transaction_hash_params.to_string(),
                };
                use crate::schema::store_intent_solana_events::dsl::store_intent_solana_events;
                let result = diesel::insert_into(store_intent_solana_events)
                    .values(&store_intent_solana_data)
                    .execute(connection);
                log::warn!("StoreIntent id: {:?}", e.intent.intent_id.clone());
                info!("StoreIntent id: {:?}", e.intent.intent_id.clone());
                if result.is_err() {
                    info!("StoreIntent id: {:?}", e.intent.intent_id.clone());
                    log::error!("StoreIntent id: {:?}", e.intent.intent_id.clone());
                }

                let e = e2;

                use crate::schema::solana_ethereum_intents::dsl::solana_ethereum_intents;
                //parse into u64
                let amount_out_var: i64 = e.intent.amount_out.parse::<i64>().unwrap_or(0);
                // let symbol_in = get_cmc_symbol_by_smart_contract_address(e.intent.token_in.to_string(), connection);
                // let symbol_out = get_cmc_symbol_by_smart_contract_address(e.intent.token_out.to_string(), connection);
                let token_in_price = crate::price_client::get_price(e.intent.token_in.to_string())
                    .await
                    .unwrap_or(None);
                let token_in_price = match token_in_price {
                    Some(x) => Some(x.price),
                    None => None,
                };
                let token_out_price =
                    crate::price_client::get_price(e.intent.token_out.to_string())
                        .await
                        .unwrap_or(None);
                let token_out_price = match token_out_price {
                    Some(x) => Some(x.price),
                    None => None,
                };

                // crate::price_client::
                let solana_intents_item = crate::models::SolanaEthIntents {
                    intent_id: e.intent.intent_id.clone(),
                    user_in: e.intent.user_in.to_string(),
                    user_out: e.intent.user_out,
                    token_in: e.intent.token_in.to_string(),
                    price_token_in: token_in_price,
                    amount_in: e.intent.amount_in as i64,
                    token_out: e.intent.token_out.to_string(),
                    price_token_out: token_out_price,
                    amount_out: amount_out_var,
                    winner_solver: e.intent.winner_solver,
                    creation_timestamp_in_sec: e.intent.creation_timestamp_in_sec as i64,
                    timeout_timestamp_in_sec: e.intent.timeout_timestamp_in_sec as i64,
                    single_domain: e.intent.single_domain,
                    transaction_hash: transaction_hash_params.to_string(),
                    is_cancelled: false,
                    is_solved: false,
                    cancelled_timestamp_in_sec: None,
                    solved_timestamp_in_sec: None,
                    solver_transfer_data_winner_solver: None,
                    solver_transfer_data_token: None,
                    solver_transfer_data_user: None,
                    solver_transfer_data_amount: None,
                    chain_id: 1, //0 for ethereum, 1 for solana
                    creation_slot: Some(slot as i64),
                    timeout_slot: None,
                    cancelled_slot: None,
                    solved_slot: None,
                };
                let result = diesel::insert_into(solana_ethereum_intents)
                    .values(solana_intents_item)
                    .execute(connection);
                log::warn!("Solana Eth Intent table: {:?}", e.intent.intent_id.clone());
                info!("Solana Eth Intent table: {:?}", e.intent.intent_id);
                if result.is_err() {
                    info!("Solana Eth Intent table: {:?}", e.intent.intent_id.clone());
                    log::error!("Solana Eth Intent table: {:?}", e.intent.intent_id.clone());
                    log::error!("Solana Eth Intent table: {:?}", result);
                }
            }
            Event::Contract(ContractEvent::SendFundsToUserCrossChain(e)) => {
                let intent_id_data = e.memo.split(",").collect::<Vec<&str>>();
                if intent_id_data.len() < 1 {
                    log::error!(
                        "No intent_id found in SendFundsToUserCrossChain: {:?}",
                        e.memo
                    );
                    info!(
                        "No intent_id found in SendFundsToUserCrossChain: {:?}",
                        e.memo
                    );
                    continue;
                }
                let intent_id_data = intent_id_data[0].to_string();
                let current_time = chrono::Utc::now().timestamp();
                use crate::schema::solana_ethereum_intents::dsl::solana_ethereum_intents;
                let result = diesel::update(
                    solana_ethereum_intents.filter(intent_id.eq(intent_id_data.clone())),
                )
                .set((
                    is_solved.eq(true),
                    solved_timestamp_in_sec.eq(current_time),
                    solved_slot.eq(slot as i64),
                ))
                .execute(connection);
                log::warn!("SendFundsToUserCrossChain: {:?}", intent_id_data);
                info!("SendFundsToUserCrossChain: {:?}", intent_id_data);
                if result.is_err() {
                    info!("SendFundsToUserCrossChain: {:?}", intent_id_data);
                    log::error!("SendFundsToUserCrossChain: {:?}", intent_id_data);
                }
            }
            Event::Parsed(ParsedEvent::OnCancelIntent(ev)) => {
                let current_time = ev.tx_time as i64;
                use crate::schema::solana_ethereum_intents::dsl::solana_ethereum_intents;
                let result = diesel::update(
                    solana_ethereum_intents.filter(intent_id.eq(ev.intent_id.clone())),
                )
                .set((
                    is_cancelled.eq(true),
                    cancelled_timestamp_in_sec.eq(current_time),
                    cancelled_slot.eq(slot as i64),
                ))
                .execute(connection);
                log::info!("OnCancelIntent: {:?}", intent_id);
                if let Err(e) = result {
                    log::error!("OnCancelIntent error: {}, {e:?}", ev.intent_id);
                }
            }
            _ => {}
        }
    }
}
