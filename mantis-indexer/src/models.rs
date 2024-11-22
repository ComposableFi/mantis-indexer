use diesel::prelude::*;

#[derive(Insertable, Queryable, Selectable, Debug)]
#[diesel(table_name = crate::schema::store_intent_solana_events)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct IntentStoreSolanaEvents {
    pub id: i32,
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

#[derive(Insertable, Queryable, Selectable, Debug)]
#[diesel(table_name = crate::schema::update_auction_data_solana_events)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct UpdateAuctionDataSolanaEvents{
    pub id: i32,
    pub intent_id: String,
    pub amount_out: String,
    pub winner_solver: String,
    pub transaction_hash: String,
}

#[derive(Insertable, Queryable, Selectable, Debug)]
#[diesel(table_name = crate::schema::send_funds_to_user_solana_events)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct SendFundsToUserSolanaEvents{
    pub id: i32,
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

#[derive(Insertable, Queryable, Selectable, Debug)]
#[diesel(table_name = crate::schema::on_timeout_solana_events)]
#[diesel(check_for_backend(diesel::pg::Pg))]
pub struct OnTimeoutSolanaEvents{
    pub id: i32,
    pub intent_id: String,
    pub token_mint: String,
    pub amount: i64,
    pub transaction_hash: String,
}