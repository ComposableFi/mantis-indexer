use diesel::{pg::PgConnection, Connection};
use dotenvy::dotenv;
use std::env;

use diesel::prelude::*;
use bridge_escrow::events::Event;

/// Setup logging to display on the console
pub fn setup_logging(log_level: log::LevelFilter) {
    env_logger::builder()
        .filter_level(log_level)
        .format_timestamp(None)
        .init();
}

/// Establishes connection with the database
pub fn establish_connection() -> PgConnection {
    dotenv().ok();

    let database_url = env::var("GUEST_CHAIN_EXPLORER").expect("DATABASE_URL must be set");
    PgConnection::establish(&database_url)
        .unwrap_or_else(|_| panic!("Error connecting to {}", database_url))
}

pub fn store_solana_events(
    events: Vec<Event>,
    connection: &mut PgConnection,
    transaction_hash: String,
) {
    for i in events{
        match i{
            Event::OnTimeout(e) => {
                let timeout_event = crate::models::OnTimeoutSolanaEvents {
                    id: 0,
                    intent_id: e.intent_id,
                    token_mint: e.token_mint,
                    amount: e.amount as i64,
                    transaction_hash: transaction_hash.clone(),
                };
                use crate::schema::on_timeout_solana_events::dsl::on_timeout_solana_events;
                let _ = diesel::insert_into(on_timeout_solana_events)
                    .values(&timeout_event)
                    .execute(connection);
            }
            Event::UpdateAuctionData(e) => {
                let update_auction_data = crate::models::UpdateAuctionDataSolanaEvents {
                    id: 0,
                    intent_id: e.intent_id,
                    amount_out: e.amount_out,
                    winner_solver: e.winner_solver,
                    transaction_hash: transaction_hash.clone(),
                };
                use crate::schema::update_auction_data_solana_events::dsl::update_auction_data_solana_events;
                let _ = diesel::insert_into(update_auction_data_solana_events)
                    .values(&update_auction_data)
                    .execute(connection);
            }
            Event::SendFundsToUser(e) => {
                let send_funds_to_user_solana_data = crate::models::SendFundsToUserSolanaEvents {
                    id: 0,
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
                    transaction_hash: transaction_hash.clone(),
                };
                use crate::schema::send_funds_to_user_solana_events::dsl::send_funds_to_user_solana_events;
                let _ = diesel::insert_into(send_funds_to_user_solana_events)
                    .values(&send_funds_to_user_solana_data)
                    .execute(connection);
            }
            Event::StoreIntent(e) => {
                let store_intent_solana_data = crate::models::IntentStoreSolanaEvents {
                    id: 0,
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
                    transaction_hash: transaction_hash.clone(),
                };
                use crate::schema::store_intent_solana_events::dsl::store_intent_solana_events;
                let _ = diesel::insert_into(store_intent_solana_events)
                    .values(&store_intent_solana_data)
                    .execute(connection);
            }
            // Event::OnReceiveTransfer(e) => {
            //     let _ = diesel::insert_into(crate::schema::on_receive_transfer)
            //         .values(&e)
            //         .execute(connection);
            // }
            // Event::SendFundsToUser(e) => {
            //     let _ = diesel::insert_into(crate::schema::send_funds_to_user)
            //         .values(&e)
            //         .execute(connection);
            // }
            // Event::SendFundsToUserCrossChain(e) => {
            //     let _ = diesel::insert_into(crate::schema::send_funds_to_user_cross_chain)
            //         .values(&e)
            //         .execute(connection);
            // }
            // Event::OnTimeout(e) => {
            //     let _ = diesel::insert_into(crate::schema::on_timeout)
            //         .values(&e)
            //         .execute(connection);
            // }
            _ => {}
        }
    }
}

