CREATE TABLE cmc_symbols (
  id SERIAL PRIMARY KEY,
  smart_contract_address VARCHAR NOT NULL UNIQUE,
  cmc_symbol VARCHAR NOT NULL
);