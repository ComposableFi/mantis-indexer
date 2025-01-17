# mantis-indexer
mantis indexer



./run_dockers.sh 

diesel migration run --database-url=postgres://postgres:password@localhost/postgres

MANTIS_EXPLORER=postgres://postgres:password@localhost/postgres SOLANA_RPC=ws://mainnet.helius-rpc.com/?api-key=5ae782d8-6bf6-489c-b6df-ef7e6289e193 ETHEREUM_RPC=https://eth-mainnet.g.alchemy.com/v2/PeIpeQGQia8K97iZc0P29f0WXsDITifd cargo run


PORT=8888 MANTIS_EXPLORER=postgres://postgres:password@localhost/postgres SOLANA_RPC=ws://mainnet.helius-rpc.com/?api-key=5ae782d8-6bf6-489c-b6df-ef7e6289e193 ETHEREUM_RPC=https://eth-mainnet.g.alchemy.com/v2/PeIpeQGQia8K97iZc0P29f0WXsDITifd cargo run
