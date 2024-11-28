-- Migration script to add a UNIQUE constraint to the `intent_id` column in `solana_ethereum_intents` table
ALTER TABLE solana_ethereum_intents
ADD CONSTRAINT unique_intent_id UNIQUE (intent_id);