ALTER TABLE solana_ethereum_intents
DROP COLUMN IF EXISTS price_token_in,
DROP COLUMN IF EXISTS price_token_out;