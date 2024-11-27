-- Your SQL goes here
CREATE TABLE settings (
  id SERIAL PRIMARY KEY,
  last_searched_hash VARCHAR,
  updated_time BIGINT
)