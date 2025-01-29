pub mod ethereum;
pub mod solana;

use crate::env;
use crate::ethereum::ethereum_chain::get_current_block_number_ethereum;
use crate::solana::solana_chain::get_current_block_number_mantis;
use crate::solana::solana_chain::get_current_block_number_solana;
use ethers::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::time::sleep;
use tokio::time::Duration;


// pub const ESCROW_SC_ETHEREUM: &str = "0x393D402F48F0F468030082b5410a58cA2231FD34";

pub const ESCROW_SC_ETHEREUM: &str = "0x2D7bfe212d8ac7a75D4566C67aB3C1dFBcEC633E";
// pub const ESCROW_SC_ETHEREUM: &str = "0x64e78873057769a5fd9a2278e6820666ec7e87f9";
pub const ESCROW_SC_SOLANA: &str = "AhfoGVmS19tvkEG2hBuZJ1D6qYEjyFmXZ1qPoFD6H4Mj";

// to check tx_proofs (user & solver)
pub async fn init_system() {
    let ethereum_rpc = env::var("ETHEREUM_RPC").expect("ETHEREUM_RPC must be set");
    let solana_rpc = env::var("SOLANA_RPC").expect("SOLANA_RPC must be set");
    // let mantis_rpc = env::var("MANTIS_RPC").expect("MANTIS_RPC must be set");
    // get_current_block_number_solana(&solana_rpc).await;
    // get_current_block_number_mantis(&mantis_rpc).await;
    let _ = get_current_block_number_ethereum(&ethereum_rpc).await;
}
