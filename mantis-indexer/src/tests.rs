use std::{env, rc::Rc, str::FromStr};

use alloy_primitives::{Log, B256};
use solana_sdk::{
    bs58,
    signature::{read_keypair_file, Keypair},
};

#[test]
pub fn test_hex() {
    B256::from_str("0xbbb1eab7a637e53a5470d2cf2921ff7b00ed49cca1d5ee21bea32074e0a58287")
        .expect("should");
}

// use crate::{chains::solana_cancel_intent::user_cancel_intent, ethereum::ethereum_chain::ethereum_cancel_intent, ESCROW_SC_ETHEREUM};

//  #[test]
// pub fn test_cancel_intent_single_domain_solana() {
//     let private_key_bytes =
//         bs58::decode("5uTXECdqK5rj8HFcJ6kE2eSVffvpEwwaMitAstQ61XhXqb88eBNqaS4BV7zwGdDuNQU5CH5Y2uUtyev9u5hAJUsM")
//             .into_vec()
//             .expect("Failed to decode Base58 private key");

//     let wallet =
//         Rc::new(Keypair::from_bytes(&private_key_bytes).expect("Failed to create keypair"));
//     // let wallet = Rc::new(read_keypair_file("./keypair.json").unwrap());
//     let intent_id = "LI6heG";
//     let token_in = "oreoU2P8bN6jkk3jbaiVxYnG1dCXcYxwhwyK9jSybcp";
//     let auctioneer = "5zCZ3jk8EZnJyG7fhDqD6tmqiYTLZjik5HUpGMnHrZfC";
//     let auctioneer_state = None;
//     let client = None;

//     user_cancel_intent(Some(wallet), auctioneer_state, client, token_in, auctioneer, intent_id);
// }

// #[tokio::test]
// pub async fn test_cancel_intent_single_domain_ethereum() {
//     let rpc_url = "https://eth-mainnet.g.alchemy.com/v2/PeIpeQGQia8K97iZc0P29f0WXsDITifd".to_string();
//     let private_key = "76747e7a75d800de658a4dc91f5d1eaa6b1ce910a2d23b775bbc2af6ce3f01fc".to_string();
//     let intend_id = "11".to_string();
//     let account = vec![];

//     ethereum_cancel_intent(&rpc_url,
//         &private_key,
//         ESCROW_SC_ETHEREUM,
//         &intend_id,
//         true,
//         account).await.expect("Failed to cancel intent");
// }
