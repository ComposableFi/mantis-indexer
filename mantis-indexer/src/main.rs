mod chains;
mod merkle_tree;

use crate::solana::solana_chain::solana_listening;
use actix_web::{web, App, HttpResponse, HttpServer, Responder};
use ethereum::ethereum_chain::ethereum_listening;
use log::{info, LevelFilter};
use models::SolanaEthIntents;
use serde::{Deserialize, Serialize};
use solana_sdk::pubkey::Pubkey;
use core::option::Option;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use std::{env, panic, result, thread};
use tokio::net::TcpListener;
use tokio::sync::broadcast;
use utoipa::ToSchema;
use utoipa::{
    openapi::security::{ApiKey, ApiKeyValue, SecurityScheme},
    Modify, OpenApi,
};
use utoipa_swagger_ui::SwaggerUi;

mod cmc;
mod price_client;

mod models;
mod schema;
mod utils;

use crate::chains::*;
use crate::schema::solana_ethereum_intents::is_cancelled;
use crate::utils::PeriodEnum;

#[cfg(test)]
mod tests;

#[derive(Serialize, Deserialize, Clone, Debug, ToSchema)]
pub struct IntentResp {
    pub data: Vec<Intent>,
    pub total_count: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, ToSchema)]
pub struct Intent {
    pub id: i32,
    pub intent_id: String,
    pub is_cancelled: bool,
    pub is_solved: bool,
    pub user_in: String,
    pub user_out: String,
    pub token_in: String,
    pub amount_in: i64,
    pub token_out: String,
    pub amount_out: i64,
    pub winner_solver: String,
    pub creation_timestamp_in_sec: i64,
    pub timeout_timestamp_in_sec: i64,
    pub cancelled_timestamp_in_sec: Option<i64>,
    pub solved_timestamp_in_sec: Option<i64>,
    pub single_domain: bool,
    pub transaction_hash: String,
    pub chain_id: i64,
    pub status: u8, // 0 = Pending, 1 = Timeout, 2 = Cancelled by User, 3 = Solved
    pub price_token_in: Option<f64>,
    pub price_token_out: Option<f64>,
}

#[derive(Deserialize, Serialize)]
pub struct GetIntentsQuery {
    pub search: Option<String>,              // Optional search term
    pub period: Option<u8>,                  // Optional period filter
    pub period_seconds: Option<u64>,         // Optional period seconds filter
    pub timeout_period_seconds: Option<u64>, // Optional timeout period seconds filter
    pub chain: Option<u8>,                   // Optional chain filter
    pub limit: Option<u32>,                  // Optional limit
    pub page: Option<u32>,                   // Optional page
    pub is_solved: Option<bool>,
    pub is_cancelled: Option<bool>,
    pub is_timedout: Option<bool>,
}

#[derive(Deserialize, Serialize)]
pub struct GetStatsQuery {
    pub period: Option<u8>,        // Optional period filter
    pub chain: Option<u8>,         // Optional chain filter
    pub solved_only: Option<bool>, // Optional chain filter
}

#[derive(Deserialize, Serialize)]
pub struct GetVolumeQuery {
    pub timestamp: Option<i64>,
    pub period: Option<u8>,        // Optional period filter
    pub chain: Option<u8>,         // Optional chain filter
    pub solved_only: Option<bool>, // Optional chain filter
}

pub const MANTIS_INDEXER_ADMIN2024: &str = "MantisIndexerAdmin2024";

#[utoipa::path(
    get,
    path = "/api/domain/getintents",
    params(
        ("search" = String, Query, description = "Search term to filter intents"),
        ("period" = u8, Query, description = "Period filter, 0 = All, 1 = Today, 2 = Last 7 days, 3 = Last 30 days"),
        ("period_seconds" = u64, Query, description = "Period seconds"),
        ("timeout_period_seconds" = u64, Query, description = "Period for timeouts seconds"),
        ("chain" = u8, Query, description = "Chain filter, 0 = All, 1 = Ethereum, 2 = Solana"),
        ("limit" = u32, Query, description = "Limit the number of results"),
        ("page" = u32, Query, description = "Pagination page number"),
        ("is_solved" = bool, Query, description = "Return only solved/unsolved intents"),
        ("is_cancelled" = bool, Query, description = "Return only cancelled/not cancelled intents"),
        ("is_timedout" = bool, Query, description = "Return only timedout/not timedout intents"),
    ),
    responses(
        (status = 200, description = "Successful response", body = IntentResp),
        (status = 400, description = "Invalid request parameters")
    )
)]
pub async fn get_intents(query: web::Query<GetIntentsQuery>) -> impl Responder {
    let connection = &mut crate::utils::establish_connection();
    let query_params = query.into_inner();
    let mut search = query_params.search.unwrap_or_else(|| "".to_string());
    let period = query_params.period.unwrap_or(0); // Default period if not provided
    let chain = query_params.chain.unwrap_or(0); // Default chain if not provided
    let limit = query_params.limit.unwrap_or(100); // Default limit if not provided
    let page = query_params.page.unwrap_or(1); // Default page if not provided

    search = search.trim().to_string();

    let period_enum = period.into();
    let timeout_period = query_params.timeout_period_seconds.map(Duration::from_secs);
    let period_seconds = query_params.period_seconds.map(Duration::from_secs);
    use crate::models::SelectSolanaEthIntents;
    let result: (Vec<SelectSolanaEthIntents>, i64) = utils::get_eth_solana_intents(
        search,
        period_enum,
        period_seconds,
        timeout_period,
        chain.into(),
        limit,
        page,
        query_params.is_solved,
        query_params.is_cancelled,
        query_params.is_timedout,
        connection,
    );
    let mut ret = vec![];
    for i in result.0 {
        let current_time = chrono::Utc::now().timestamp();
        let mut timeout_timestamp_in_sec = i.timeout_timestamp_in_sec;
        if i.chain_id == 0 {
            timeout_timestamp_in_sec = i.creation_timestamp_in_sec + timeout_timestamp_in_sec;
        }
        //status 0 - pending, 1 - timeout, 2 - cancelled, 3 - solved
        let status = if i.is_cancelled {
            2
        } else if i.is_solved {
            3
        } else if current_time > timeout_timestamp_in_sec {
            //check if pending but maybe expired
            1
        } else {
            0
        };

        let ret_item = Intent {
            id: i.id,
            intent_id: i.intent_id,
            is_cancelled: i.is_cancelled,
            is_solved: i.is_solved,
            user_in: i.user_in,
            user_out: i.user_out,
            token_in: i.token_in,
            amount_in: i.amount_in,
            token_out: i.token_out,
            amount_out: i.amount_out,
            winner_solver: i.winner_solver,
            creation_timestamp_in_sec: i.creation_timestamp_in_sec,
            timeout_timestamp_in_sec: i.timeout_timestamp_in_sec,
            cancelled_timestamp_in_sec: i.cancelled_timestamp_in_sec,
            solved_timestamp_in_sec: i.solved_timestamp_in_sec,
            single_domain: i.single_domain,
            transaction_hash: i.transaction_hash,
            chain_id: i.chain_id,
            status: status,
            price_token_in: i.price_token_in,
            price_token_out: i.price_token_out,
        };
        ret.push(ret_item);
    }
    let x = IntentResp {
        data: ret,
        total_count: result.1,
    };

    HttpResponse::Ok().body(serde_json::to_string(&x).unwrap())
}

#[utoipa::path(
    get,
    path = "/api/domain/getintent/{search}",
    params(
        ("search" = String, Path, description = "Intent id or tx hash")
    ),
    responses(
        (status = 200, description = "Successfully retrieved the intent", body = IntentResp),
        (status = 404, description = "Intent not found"),
        (status = 500, description = "Internal server error")
    )
)]
pub async fn get_intent(
    search: web::Path<String>, // Extracting intent_id from the URL path
) -> impl Responder {
    let connection = &mut crate::utils::establish_connection();
    // Fetch the intent by ID using the provided function
    let result = utils::get_intent_by_intent_id_or_tx_hash(search.into_inner(), connection);

    for i in result {
        let current_time = chrono::Utc::now().timestamp();
        let status = if i.is_cancelled {
            2
        } else if i.is_solved {
            3
        } else if i.timeout_timestamp_in_sec > current_time {
            //check if pending but maybe expired
            1
        } else {
            0
        };
        let ret_item = Intent {
            id: i.id,
            intent_id: i.intent_id,
            is_cancelled: i.is_cancelled,
            is_solved: i.is_solved,
            user_in: i.user_in,
            user_out: i.user_out,
            token_in: i.token_in,
            amount_in: i.amount_in,
            token_out: i.token_out,
            amount_out: i.amount_out,
            winner_solver: i.winner_solver,
            creation_timestamp_in_sec: i.creation_timestamp_in_sec,
            timeout_timestamp_in_sec: i.timeout_timestamp_in_sec,
            cancelled_timestamp_in_sec: i.cancelled_timestamp_in_sec,
            solved_timestamp_in_sec: i.solved_timestamp_in_sec,
            single_domain: i.single_domain,
            transaction_hash: i.transaction_hash,
            chain_id: i.chain_id,
            status: status,
            price_token_in: i.price_token_in,
            price_token_out: i.price_token_out,
        };
        let x = IntentResp {
            data: vec![ret_item],
            total_count: 1,
        };

        return HttpResponse::Ok().body(serde_json::to_string(&x).unwrap());
    }
    return HttpResponse::NotFound().finish();
}

#[derive(Deserialize, Serialize)]
pub struct GetAllocationQuery {
    pub search: String,              // Optional search term
    pub allocation: Option<String>,          // Optional allocation filter
}


#[utoipa::path(
    get,
    path = "/api/domain/vesting",
    params(
        ("search" = String, Query, description = "solana public key"),
        ("allocation" = String, Query, description = "allocation. 'devnet' for devnet, 'seed' for seed mainnet allocation")
    ),
    responses(
        (status = 200, description = "Successfully retrieved the proofs", body = VestingData),
        (status = 404, description = "data not found"),
        (status = 500, description = "Internal server error")
    )
)]
pub async fn vesting(
    query: web::Query<GetAllocationQuery>, // Extracting intent_id from the URL path
) -> impl Responder {

    let search = query.into_inner();
    let allocation = search.allocation.unwrap_or("devnet".to_string());
    let search = search.search;
    let allocations_file = &[
        "devnet",
        "seed",
        "advisors",
        "angels",
        "cliff",
        "solvers",
        "solana",
        "seriesaangular",
        "liquidity_round",
        "single_advisor",
        "polychain",
        "6_month_lock_24_month_vest",
        "angular_single"
    ];
    if allocations_file.to_vec().iter().find(|&&x| x == allocation).is_none() {
        return HttpResponse::NotFound().finish();
    }
    let file = "/data/mantis-indexer/mantis-indexer/{}.csv".replace("{}", &allocation.to_string());
    let data = get_vesting_data_from_csv(&file, &search);
    // let data = get_vesting_data_from_csv("/data/mantis-indexer/mantis-indexer/vesting.csv", &search.into_inner());
    if data.is_none() {
        return HttpResponse::NotFound().finish();
    }
    HttpResponse::Ok().body(serde_json::to_string(&data.unwrap()).unwrap())
}

pub fn setup_logging() {
    env_logger::builder()
        .filter_level(LevelFilter::Info)
        .format_module_path(false)
        .init();
}

#[derive(Serialize, Deserialize, ToSchema)]
struct CmcSymbolsStoreParams {
    smart_contract_address: String,
    cmc_symbol: String,
    secret: String,
}

//post method to store new CmcSymbols
#[utoipa::path(
    post,
    path = "/api/domain/storecmc",
    params(
        ("cmc_symbol" = CmcSymbolsStoreParams, description = "The CmcSymbol to store")
    ),
    responses(
        (status = 200, description = "Successfully stored the CmcSymbol", body = String),
        (status = 400, description = "Invalid request parameters")
    )
)]
pub async fn store_cmc_symbol(
    cmc_symbol: web::Json<CmcSymbolsStoreParams>, // Extracting intent_id from the URL path
) -> impl Responder {
    let connection = &mut crate::utils::establish_connection();
    let post_params = cmc_symbol.into_inner();
    // Fetch the intent by ID using the provided function

    //check the secret
    if post_params.secret != MANTIS_INDEXER_ADMIN2024 {
        return HttpResponse::BadRequest().body("Invalid secret");
    }

    let result = utils::insert_cmc_symbol(
        post_params.smart_contract_address,
        post_params.cmc_symbol,
        connection,
    );
    if result.is_ok() {
        return HttpResponse::Ok().body("Successfully stored the CmcSymbol");
    } else {
        return HttpResponse::BadRequest().body("Failed to store the CmcSymbol");
    }
}

//delete symbol
#[utoipa::path(
    post,
    path = "/api/domain/deletecmc",
    params(
        ("cmc_symbol" = CmcSymbolsStoreParams, description = "The CmcSymbol to delete")
    ),
    responses(
        (status = 200, description = "Successfully deleted the CmcSymbol", body = String),
        (status = 400, description = "Invalid request parameters")
    )
)]
pub async fn del_cmc_symbol(
    cmc_symbol: web::Json<CmcSymbolsStoreParams>, // Extracting intent_id from the URL path
) -> impl Responder {
    let connection = &mut crate::utils::establish_connection();
    let post_params = cmc_symbol.into_inner();
    // Fetch the intent by ID using the provided function

    //check the secret
    if post_params.secret != MANTIS_INDEXER_ADMIN2024 {
        return HttpResponse::BadRequest().body("Invalid secret");
    }

    let result = utils::delete_cmc_symbol(post_params.smart_contract_address, connection);
    if result.is_ok() {
        return HttpResponse::Ok().body("Successfully deleted the CmcSymbol");
    } else {
        return HttpResponse::BadRequest().body("Failed to delete the CmcSymbol");
    }
}

//return list of cmc symbols
#[utoipa::path(
    get,
    path = "/api/domain/getcmc",
    responses(
        (status = 200, description = "Successfully retrieved the CmcSymbols", body = String),
        (status = 400, description = "Invalid request parameters")
    )
)]
pub async fn get_cmc_symbols() -> impl Responder {
    let connection = &mut crate::utils::establish_connection();
    let result = utils::select_all_cmc_symbols(connection);
    let mut ret = vec![];
    for i in result {
        let ret_item = format!(
            "Smart Contract Address: {}, Cmc Symbol: {}",
            i.smart_contract_address, i.cmc_symbol
        );
        ret.push(ret_item);
    }
    HttpResponse::Ok().body(serde_json::to_string(&ret).unwrap())
}

#[utoipa::path(
    get,
    path = "/api/domain/getstats",
    params(
        ("period" = u8, Query, description = "Period filter, 0 = All, 1 = Today, 2 = Last 7 days, 3 = Last 30 days"),
        ("chain" = u8, Query, description = "Chain filter, 0 = All, 1 = Ethereum, 2 = Solana"),
        ("solved_only" = bool, Query, description = "Only return solved intents, default false")
    ),
    responses(
        (status = 200, description = "Successfully retrieved the stats", body = String),
        (status = 400, description = "Invalid request parameters")
    )
)]
pub async fn get_stats(query: web::Query<GetStatsQuery>) -> impl Responder {
    let connection = &mut crate::utils::establish_connection();
    let query_params = query.into_inner();
    let period = query_params.period.unwrap_or(0); // Default period if not provided
    let chain = query_params.chain.unwrap_or(0); // Default chain if not provided
    let solved_only = query_params.solved_only.unwrap_or(false); // Default chain if not provided

    let result = utils::stats(period.into(), chain.into(), solved_only, connection).await;
    HttpResponse::Ok().body(serde_json::to_string(&result).unwrap())
}

#[utoipa::path(
    get,
    path = "/api/domain/getpoints",
    params(
        ("period" = u8, Query, description = "Period filter, 0 = All, 1 = Today, 2 = Last 7 days, 3 = Last 30 days"),
        ("chain" = u8, Query, description = "Chain filter, 0 = All, 1 = Ethereum, 2 = Solana"),
        ("solved_only" = bool, Query, description = "Only return solved intents, default false")
    ),
    responses(
        (status = 200, description = "Successfully retrieved the stats", body = String),
        (status = 400, description = "Invalid request parameters")
    )
)]
pub async fn get_points(query: web::Query<GetStatsQuery>) -> impl Responder {
    let connection = &mut crate::utils::establish_connection();
    let query_params = query.into_inner();
    let period = query_params.period.unwrap_or(0); // Default period if not provided
    let chain = query_params.chain.unwrap_or(0); // Default chain if not provided
    let solved_only = query_params.solved_only.unwrap_or(false); // Default chain if not provided

    let result = utils::stats_points(period.into(), chain.into(), solved_only, connection).await;
    HttpResponse::Ok().body(serde_json::to_string(&result).unwrap())
}

#[utoipa::path(
    get,
    path = "/api/domain/getvolume",
    params(
        ("timestamp" = u64, Query, description = "Rightmost timestamp to consired and filter"),
        ("period" = u8, Query, description = "Period filter, 0 = All, 1 = Today, 2 = Last 7 days, 3 = Last 30 days"),
        ("chain" = u8, Query, description = "Chain filter, 0 = All, 1 = Ethereum, 2 = Solana"),
        ("solved_only" = bool, Query, description = "Only return solved intents, default false")
    ),
    responses(
        (status = 200, description = "Successfully retrieved the stats", body = String),
        (status = 400, description = "Invalid request parameters")
    )
)]
pub async fn get_volume(query: web::Query<GetVolumeQuery>) -> impl Responder {
    let connection = &mut crate::utils::establish_connection();
    let query_params = query.into_inner();
    let timestamp = query_params.timestamp;
    let period = query_params.period.unwrap_or(0); // Default period if not provided
    let chain = query_params.chain.unwrap_or(0); // Default chain if not provided
    let solved_only = query_params.solved_only.unwrap_or(false); // Default chain if not provided

    let result = utils::volume(
        timestamp,
        period.into(),
        chain.into(),
        solved_only,
        connection,
    )
    .await;
    HttpResponse::Ok().body(serde_json::to_string(&result).unwrap())
}

// #[tokio::main]
async fn main2() {
    dotenv::dotenv().ok();
    init_system().await;
    setup_logging();

    log::error!(target:"mantis", "Starting the server");
    log::info!(target:"mantis", "Starting the server");
    log::warn!(target:"mantis", "Starting the server");
    log::debug!(target:"mantis", "Starting the server");

    // let (tx, _rx) = broadcast::channel(50);
    // let tx = Arc::new(tx);

    // let tx_clone = Arc::clone(&tx);
    let handle0 = tokio::spawn(async {
        match ethereum_listening().await {
            Ok(_) => info!("Ethereum listening finished"),
            Err(e) => panic!("Ethereum listening failed with error: {}", e),
        }
    });

    // let tx_clone = Arc::clone(&tx);
    // let handle1 = tokio::spawn(async {
    //     match solana_listening(tx_clone).await {
    //         Ok(_) => info!("Solana listening finished"),
    //         Err(e) => panic!("Solana listening failed with error: {}", e),
    //     }
    // });

    if let Err(e) = handle0.await {
        panic!("Ethereum Task panicked: {:?}", e);
    }
    // if let Err(e) = handle1.await {
    //     panic!("Solana Task panicked: {:?}", e);
    // }
}

#[actix_web::main(flavor = "multi_thread", thread_count = 4)]
async fn main() -> std::io::Result<()> {
    dotenv::dotenv().ok();
    init_system().await;

    setup_logging();

    log::error!("Starting the server");
    log::info!("Starting the server");
    log::warn!("Starting the server");
    log::debug!("Starting the server");

    // let current_time_ms = chrono::Utc::now().timestamp_millis();
    // let mut client = cmc::RemoteApiPriceClient::new("5775a359-34ba-40e7-93fa-e442b4c9fc81".to_string());
    // let price = client.get_historical_price("BTC".to_string(), current_time_ms as u64).await.unwrap();
    // log::warn!("Price: {:?}", price);
    // let x = price_client::get_price("J1toso1uCk3RLmjorhTtrVwY9HJ7X8V9yYac6Y7kGCPn".to_string()).await.unwrap();
    // log::warn!("Price: {:?}", x);
    // let x = price_client::get_price("0x2260fac5e5542a773aa44fbcfedf7c193bc2c599".to_string()).await.unwrap();
    // log::warn!("Price: {:?}", x);

    // let x = price_client::get_price("JUPyiwrYJFskUPiHa7hkeR8VUtAeFoSYbKedZNsDvCN".to_string()).await.unwrap();
    // log::warn!("Price: {:?}", x);

    let x = price_client::get_price("CefZxozhhxK88XPJoeWBczYSaBPd35tsKnziTH6Cpump".to_string())
        .await
        .unwrap();
    // let x = price_client::get_price("EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v".to_string()).await.unwrap();
    // let x = price_client::get_price("Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB".to_string()).await.unwrap();
    log::warn!("price: {:?}", x);

    // let connection = &mut crate::utils::establish_connection();
    // let x = SolanaEthIntents{
    //     intent_id: "1".to_string(),
    //     is_cancelled: false,
    //     is_solved: false,
    //     user_in: "user_in".to_string(),
    //     user_out: "user_out".to_string(),
    //     token_in: "token_in".to_string(),
    //     amount_in: 1,
    //     token_out: "token_out".to_string(),
    //     amount_out: 1,
    //     winner_solver: "winner_solver".to_string(),
    //     creation_timestamp_in_sec: 1,
    //     timeout_timestamp_in_sec: 1,
    //     cancelled_timestamp_in_sec: None,
    //     solved_timestamp_in_sec: None,
    //     single_domain: false,
    //     solver_transfer_data_winner_solver: None,
    //     solver_transfer_data_token: None,
    //     solver_transfer_data_user: None,
    //     solver_transfer_data_amount: None,
    //     transaction_hash: "transaction_hash".to_string(),
    //     chain_id: 1,
    // };

    // let x2 = SolanaEthIntents{
    //     intent_id: "new_one".to_string(),
    //     is_cancelled: false,
    //     is_solved: false,
    //     user_in: "user_in".to_string(),
    //     user_out: "user_out".to_string(),
    //     token_in: "token_in".to_string(),
    //     amount_in: 1,
    //     token_out: "token_out".to_string(),
    //     amount_out: 1,
    //     winner_solver: "winner_solver".to_string(),
    //     creation_timestamp_in_sec: 1,
    //     timeout_timestamp_in_sec: 1,
    //     cancelled_timestamp_in_sec: None,
    //     solved_timestamp_in_sec: None,
    //     single_domain: false,
    //     solver_transfer_data_winner_solver: None,
    //     solver_transfer_data_token: None,
    //     solver_transfer_data_user: None,
    //     solver_transfer_data_amount: None,
    //     transaction_hash: "transaction_hash".to_string(),
    //     chain_id: 1,
    // };
    // utils::store_eth_event(x, connection);
    // utils::store_eth_event(x2, connection);

    let port = std::env::var("PORT")
        .unwrap_or("8080".to_string())
        .parse()
        .unwrap();

    let address = std::env::var("ADDRESS").unwrap_or("0.0.0.0".to_string());

    info!("Address: {}", address);
    info!("Port: {}", port);

    // let (tx, _rx) = broadcast::channel(50);
    // let tx = Arc::new(tx);

    // let tx_clone = Arc::clone(&tx);

    // Ethereum listening thread
    tokio::spawn(async {
        loop {
            let handle0 = tokio::spawn(async {
                match ethereum_listening().await {
                    Ok(_) => info!("Ethereum listening finished"),
                    Err(e) => info!("Ethereum listening failed with error: {}", e),
                };
            });
            match handle0.await {
                Ok(_) => info!("Ethereum task completed successfully."),
                Err(join_err) => {
                    if join_err.is_panic() {
                        info!("Ethereum task panicked! Restarting...");
                    } else {
                        info!("Ethereum task failed unexpectedly: {:?}", join_err);
                    }
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
    });

    // let handle0 = tokio::spawn(async {
    //     match ethereum_listening().await {
    //         Ok(_) => info!("Ethereum listening finished"),
    //         Err(e) => info!("Ethereum listening failed with error: {}", e),
    //     };
    // });

    tokio::spawn(async {
        loop {
            let handle0 = tokio::spawn(async {
                match solana_listening().await {
                    Ok(_) => info!("Solana listening finished"),
                    Err(e) => info!("Solana listening failed with error: {}", e),
                };
            });
            match handle0.await {
                Ok(_) => info!("Solana task completed successfully."),
                Err(join_err) => {
                    if join_err.is_panic() {
                        info!("Solana task panicked! Restarting...");
                    } else {
                        info!("Solana task failed unexpectedly: {:?}", join_err);
                    }
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
    });

    // let tx_clone = Arc::clone(&tx);
    // let handle1 = tokio::spawn(async {
    //     match solana_listening().await {
    //         Ok(_) => info!("Solana listening finished"),
    //         Err(e) => info!("Solana listening failed with error: {}", e),
    //     };
    // });

    #[derive(OpenApi)]
    #[openapi(
        paths(
            get_intents,
            get_intent,
            store_cmc_symbol,
            del_cmc_symbol,
            get_cmc_symbols,
            get_stats,
            get_points,
            vesting
        ),
        components(
            schemas(IntentResp),
            schemas(VestingData),
            schemas(Intent),
            schemas(CmcSymbolsStoreParams),
            schemas(crate::utils::Stats),
            schemas(crate::utils::StatsPoints),
        ),
        tags(
            (name = "todo", description = "Todo management endpoints.")
        )
    )]
    struct ApiDoc;

    use actix_cors::Cors;
    let openapi = ApiDoc::openapi();
    HttpServer::new(move || {
        App::new()
            .wrap(
                Cors::default()
                    .allow_any_origin() // Allow requests from any origin
                    .allow_any_method() // Allow any HTTP method (GET, POST, etc.)
                    .allow_any_header() // Allow any header
                    .max_age(3600), // Cache the CORS preflight response for 1 hour
            )
            .service(web::resource("/api/domain/getintents").route(web::get().to(get_intents)))
            .service(web::resource("/api/domain/getstats").route(web::get().to(get_stats)))
            .service(web::resource("/api/domain/getpoints").route(web::get().to(get_points)))
            .service(web::resource("/api/domain/getvolume").route(web::get().to(get_volume)))
            .service(web::resource("/api/domain/getcmc").route(web::get().to(get_cmc_symbols)))
            .service(
                web::resource("/api/domain/getintent/{search}").route(web::get().to(get_intent)),
            )
            .service(
                web::resource("/api/domain/vesting").route(web::get().to(vesting)),
            )
            .service(web::resource("/api/domain/storecmc").route(web::post().to(store_cmc_symbol)))
            .service(web::resource("/api/domain/deletecmc").route(web::post().to(del_cmc_symbol)))
            .service(
                SwaggerUi::new("/swagger-ui/{_:.*}").url("/api-docs/openapi.json", openapi.clone()),
            )
    })
    // .bind(("127.0.0.1", 8080))?
    .bind((address, port))?
    .run()
    .await

    // if let Err(e) = handle0.await {
    //     panic!("Ethereum Task panicked: {:?}", e);
    // }
    // if let Err(e) = handle1.await {
    //     panic!("Solana Task panicked: {:?}", e);
    // }
}

use std::str::FromStr;

fn get_vesting_data_from_csv(path: &str, pub_key: &str) -> Option<VestingData> {
    use crate::merkle_tree::airdrop_merkle_tree::AirdropMerkleTree;

    let claimant_wallet = Pubkey::from_str(pub_key).unwrap();
    let merkle_tree: AirdropMerkleTree = AirdropMerkleTree::new_from_csv(&PathBuf::from(path))
        .expect("failed to load merkle tree from file");

    let node = merkle_tree.get_node_optional(&claimant_wallet);
    if node.is_none() {
        return None;
    }

    let node = node.unwrap();

    let proof = node.proof;
    let total_locked = node.total_locked_validator + node.total_locked_searcher + node.total_locked_staker;
    let total_unlocked = node.total_unlocked_validator + node.total_unlocked_searcher + node.total_unlocked_staker;
    Some(VestingData {
        proof,
        total_locked,
        total_unlocked,
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, ToSchema)]
pub struct VestingData{
    pub proof: Option<Vec<[u8; 32]>>,
    pub total_locked: u64,
    pub total_unlocked: u64,
}


