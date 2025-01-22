use diesel::prelude::*;

#[derive(Insertable, Debug)]
#[diesel(table_name = crate::schema::store_intent_solana_events)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct IntentStoreSolanaEvents {
    pub intent_id: String,
    pub user_in: String,
    pub user_out: String,
    pub token_in: String,
    pub amount_in: i64,
    pub token_out: String,
    pub amount_out: String,
    pub winner_solver: String,
    pub creation_timestamp_in_sec: i64,
    pub timeout_timestamp_in_sec: i64,
    pub single_domain: bool,
    pub transaction_hash: String,
}

#[derive(Insertable, Debug)]
#[diesel(table_name = crate::schema::update_auction_data_solana_events)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct UpdateAuctionDataSolanaEvents {
    pub intent_id: String,
    pub amount_out: String,
    pub winner_solver: String,
    pub transaction_hash: String,
}

#[derive(Insertable, Debug)]
#[diesel(table_name = crate::schema::send_funds_to_user_solana_events)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct SendFundsToUserSolanaEvents {
    pub intent_id: String,
    pub user_in: String,
    pub user_out: String,
    pub token_in: String,
    pub amount_in: i64,
    pub token_out: String,
    pub amount_out: String,
    pub winner_solver: String,
    pub creation_timestamp_in_sec: i64,
    pub timeout_timestamp_in_sec: i64,
    pub single_domain: bool,
    pub transaction_hash: String,
}

#[derive(Insertable, Debug)]
#[diesel(table_name = crate::schema::on_timeout_solana_events)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct OnTimeoutSolanaEvents {
    pub intent_id: String,
    pub token_mint: String,
    pub amount: i64,
    pub transaction_hash: String,
}

#[derive(Insertable, Debug)]
#[diesel(table_name = crate::schema::solana_ethereum_intents)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct SolanaEthIntents {
    pub intent_id: String,
    pub is_cancelled: bool,
    pub is_solved: bool,
    pub user_in: String,
    pub user_out: String,
    pub token_in: String,
    pub price_token_in: Option<f64>,
    pub amount_in: i64,
    pub token_out: String,
    pub price_token_out: Option<f64>,
    pub amount_out: i64,
    pub winner_solver: String,
    pub creation_timestamp_in_sec: i64,
    pub timeout_timestamp_in_sec: i64,
    pub cancelled_timestamp_in_sec: Option<i64>,
    pub solved_timestamp_in_sec: Option<i64>,
    pub creation_slot: Option<i64>,
    pub timeout_slot: Option<i64>,
    pub cancelled_slot: Option<i64>,
    pub solved_slot: Option<i64>,
    pub single_domain: bool,
    pub solver_transfer_data_winner_solver: Option<String>,
    pub solver_transfer_data_token: Option<String>,
    pub solver_transfer_data_user: Option<String>,
    pub solver_transfer_data_amount: Option<i64>,
    pub transaction_hash: String,
    pub chain_id: i64,
}

#[derive(Queryable, Selectable, Debug)]
#[diesel(table_name = crate::schema::solana_ethereum_intents)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct SelectSolanaEthIntents {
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
    pub solver_transfer_data_winner_solver: Option<String>,
    pub solver_transfer_data_token: Option<String>,
    pub solver_transfer_data_user: Option<String>,
    pub solver_transfer_data_amount: Option<i64>,
    pub transaction_hash: String,
    pub chain_id: i64,

    #[diesel(sql_type = Double)] // Maps the field to Double Precision in SQL
    pub price_token_in: Option<f64>,

    #[diesel(sql_type = Double)] // Maps the field to Double Precision in SQL
    pub price_token_out: Option<f64>,

    pub creation_slot: Option<i64>,
    pub timeout_slot: Option<i64>,
    pub cancelled_slot: Option<i64>,
    pub solved_slot: Option<i64>,
}

#[derive(Insertable, Debug)]
#[diesel(table_name = crate::schema::cmc_symbols)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct CmcSymbols {
    pub smart_contract_address: String,
    pub cmc_symbol: String,
}

#[derive(Queryable, Selectable, Debug)]
#[diesel(table_name = crate::schema::cmc_symbols)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct SelectableCmcSymbols {
    pub id: i32,
    pub smart_contract_address: String,
    pub cmc_symbol: String,
}
