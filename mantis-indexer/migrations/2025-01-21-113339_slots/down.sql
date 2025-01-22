-- This file should undo anything in `up.sql`

ALTER TABLE solana_ethereum_intents
DROP COLUMN creation_slot,
DROP COLUMN timeout_slot,
DROP COLUMN cancelled_slot,
DROP COLUMN solved_slot;
