CREATE TABLE store_intent_solana_events (
  id SERIAL PRIMARY KEY,
  intent_id VARCHAR NOT NULL,
  user_in VARCHAR NOT NULL,
  user_out VARCHAR NOT NULL,
  token_in VARCHAR NOT NULL,
  amount_in BIGINT NOT NULL,
  token_out VARCHAR NOT NULL,
  amount_out VARCHAR NOT NULL,
  winner_solver VARCHAR NOT NULL,
  creation_timestamp_in_sec BIGINT NOT NULL,
  timeout_timestamp_in_sec BIGINT NOT NULL,
  single_domain BOOLEAN DEFAULT FALSE NOT NULL,
  transaction_hash VARCHAR NOT NULL
);

CREATE TABLE update_auction_data_solana_events (
  id SERIAL PRIMARY KEY,
  intent_id VARCHAR NOT NULL,
  amount_out VARCHAR NOT NULL,
  winner_solver VARCHAR NOT NULL,
  transaction_hash VARCHAR NOT NULL
);

CREATE TABLE send_funds_to_user_solana_events (
  id SERIAL PRIMARY KEY,
  intent_id VARCHAR NOT NULL,
  user_in VARCHAR NOT NULL,
  user_out VARCHAR NOT NULL,
  token_in VARCHAR NOT NULL,
  amount_in BIGINT NOT NULL,
  token_out VARCHAR NOT NULL,
  amount_out VARCHAR NOT NULL,
  winner_solver VARCHAR NOT NULL,
  creation_timestamp_in_sec BIGINT NOT NULL,
  timeout_timestamp_in_sec BIGINT NOT NULL,
  single_domain BOOLEAN DEFAULT FALSE NOT NULL,
  transaction_hash VARCHAR NOT NULL
);

CREATE TABLE on_timeout_solana_events (
  id SERIAL PRIMARY KEY,
  intent_id VARCHAR NOT NULL,
  token_mint VARCHAR NOT NULL,
  amount BIGINT NOT NULL,
  transaction_hash VARCHAR NOT NULL
);


CREATE TABLE solana_ethereum_intents (
  id SERIAL PRIMARY KEY,
  intent_id VARCHAR NOT NULL UNIQUE,
  is_cancelled BOOLEAN DEFAULT FALSE NOT NULL,
  is_solved BOOLEAN DEFAULT FALSE NOT NULL,
  user_in VARCHAR NOT NULL,
  user_out VARCHAR NOT NULL,
  token_in VARCHAR NOT NULL,
  amount_in BIGINT NOT NULL,
  token_out VARCHAR NOT NULL,
  amount_out BIGINT NOT NULL,
  winner_solver VARCHAR NOT NULL,
  creation_timestamp_in_sec BIGINT NOT NULL,
  timeout_timestamp_in_sec BIGINT NOT NULL,
  cancelled_timestamp_in_sec BIGINT NULL,
  solved_timestamp_in_sec BIGINT NULL,
  single_domain BOOLEAN DEFAULT FALSE NOT NULL,
  solver_transfer_data_winner_solver VARCHAR NULL,
  solver_transfer_data_token VARCHAR NULL,
  solver_transfer_data_user VARCHAR NULL,
  solver_transfer_data_amount BIGINT NULL,
  transaction_hash VARCHAR NOT NULL,
  chain_id BIGINT NOT NULL
);


-- CREATE TABLE solana_intents (
--   id SERIAL PRIMARY KEY,
--   intent_id VARCHAR NOT NULL,
--   user_in VARCHAR NOT NULL,
--   user_out VARCHAR NOT NULL,
--   token_in VARCHAR NOT NULL,
--   amount_in BIGINT NOT NULL,
--   token_out VARCHAR NOT NULL,
--   amount_out VARCHAR NOT NULL,
--   winner_solver VARCHAR NOT NULL,
--   creation_timestamp_in_sec BIGINT NOT NULL,
--   timeout_timestamp_in_sec BIGINT NOT NULL,
--   single_domain BOOLEAN DEFAULT FALSE NOT NULL,
--   transaction_hash VARCHAR NOT NULL,
--   is_cancelled BOOLEAN DEFAULT FALSE NOT NULL,
--   is_solved BOOLEAN DEFAULT FALSE NOT NULL
-- );
