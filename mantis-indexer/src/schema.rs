// @generated automatically by Diesel CLI.

diesel::table! {
    on_timeout_solana_events (id) {
        id -> Int4,
        intent_id -> Varchar,
        token_mint -> Varchar,
        amount -> Int8,
        transaction_hash -> Varchar,
    }
}

diesel::table! {
    send_funds_to_user_solana_events (id) {
        id -> Int4,
        intent_id -> Varchar,
        user_in -> Varchar,
        user_out -> Varchar,
        token_in -> Varchar,
        amount_in -> Int8,
        token_out -> Varchar,
        amount_out -> Varchar,
        winner_solver -> Varchar,
        creation_timestamp_in_sec -> Int8,
        timeout_timestamp_in_sec -> Int8,
        single_domain -> Bool,
        transaction_hash -> Varchar,
    }
}

diesel::table! {
    settings (id) {
        id -> Int4,
        last_searched_hash -> Nullable<Varchar>,
        updated_time -> Nullable<Int8>,
    }
}

diesel::table! {
    solana_intents (id) {
        id -> Int4,
        intent_id -> Varchar,
        user_in -> Varchar,
        user_out -> Varchar,
        token_in -> Varchar,
        amount_in -> Int8,
        token_out -> Varchar,
        amount_out -> Varchar,
        winner_solver -> Varchar,
        creation_timestamp_in_sec -> Int8,
        timeout_timestamp_in_sec -> Int8,
        single_domain -> Bool,
        transaction_hash -> Varchar,
        is_cancelled -> Bool,
        is_solved -> Bool,
    }
}

diesel::table! {
    store_intent_ethereum_events (id) {
        id -> Int4,
        intent_id -> Varchar,
        is_cancelled -> Bool,
        is_solved -> Bool,
        user_in -> Varchar,
        user_out -> Varchar,
        token_in -> Varchar,
        amount_in -> Int8,
        token_out -> Varchar,
        amount_out -> Int8,
        winner_solver -> Varchar,
        creation_timestamp_in_sec -> Int8,
        timeout_timestamp_in_sec -> Int8,
        cancelled_timestamp_in_sec -> Nullable<Int8>,
        solved_timestamp_in_sec -> Nullable<Int8>,
        single_domain -> Bool,
        solver_transfer_data_winner_solver -> Nullable<Varchar>,
        solver_transfer_data_token -> Nullable<Varchar>,
        solver_transfer_data_user -> Nullable<Varchar>,
        solver_transfer_data_amount -> Nullable<Int8>,
        transaction_hash -> Varchar,
    }
}

diesel::table! {
    store_intent_solana_events (id) {
        id -> Int4,
        intent_id -> Varchar,
        user_in -> Varchar,
        user_out -> Varchar,
        token_in -> Varchar,
        amount_in -> Int8,
        token_out -> Varchar,
        amount_out -> Varchar,
        winner_solver -> Varchar,
        creation_timestamp_in_sec -> Int8,
        timeout_timestamp_in_sec -> Int8,
        single_domain -> Bool,
        transaction_hash -> Varchar,
    }
}

diesel::table! {
    update_auction_data_solana_events (id) {
        id -> Int4,
        intent_id -> Varchar,
        amount_out -> Varchar,
        winner_solver -> Varchar,
        transaction_hash -> Varchar,
    }
}

diesel::allow_tables_to_appear_in_same_query!(
    on_timeout_solana_events,
    send_funds_to_user_solana_events,
    settings,
    solana_intents,
    store_intent_ethereum_events,
    store_intent_solana_events,
    update_auction_data_solana_events,
);
