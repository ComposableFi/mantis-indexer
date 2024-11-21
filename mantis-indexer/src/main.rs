mod chains;

use crate::solana::solana_chain::solana_listening;
use ethereum::ethereum_chain::ethereum_listening;
use std::env;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::broadcast;

mod schema;
mod models;
mod utils;

use crate::chains::*;
#[cfg(test)]
mod tests;

#[tokio::main]
async fn main() {
    dotenv::dotenv().ok();
    init_system().await;

    let (tx, _rx) = broadcast::channel(50);
    let tx = Arc::new(tx);

    let tx_clone = Arc::clone(&tx);
    let handle0 = tokio::spawn(async {
        match ethereum_listening("solana", tx_clone).await {
            Ok(_) => println!("Ethereum listening finished"),
            Err(e) => panic!("Ethereum listening failed with error: {}", e),
        }
    });

    let tx_clone = Arc::clone(&tx);
    let handle1 = tokio::spawn(async {
        match solana_listening(tx_clone).await {
            Ok(_) => println!("Solana listening finished"),
            Err(e) => panic!("Solana listening failed with error: {}", e),
        }
    });

    if let Err(e) = handle0.await {
        panic!("Ethereum Task panicked: {:?}", e);
    }
    if let Err(e) = handle1.await {
        panic!("Solana Task panicked: {:?}", e);
    }
}
