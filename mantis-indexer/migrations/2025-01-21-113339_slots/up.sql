-- Your SQL goes here

ALTER TABLE solana_ethereum_intents
ADD COLUMN creation_slot BIGINT DEFAULT NULL,
ADD COLUMN timeout_slot BIGINT DEFAULT NULL,
ADD COLUMN cancelled_slot BIGINT DEFAULT NULL,
ADD COLUMN solved_slot BIGINT DEFAULT NULL;
