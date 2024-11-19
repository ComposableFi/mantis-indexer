use anchor_client::solana_sdk::commitment_config::CommitmentConfig;
use anchor_client::solana_sdk::pubkey::Pubkey;
use anchor_client::solana_sdk::signature::{Keypair, Signer};
use anchor_client::{Client, Cluster};
use anchor_lang::{system_program, Key};
use anchor_spl::associated_token;
use anchor_spl::associated_token::get_associated_token_address;
use anyhow::Result;
// use rand::{distributions::Alphanumeric, Rng};
use solana_client::rpc_config::RpcSendTransactionConfig;
use solana_sdk::bs58;
use solana_sdk::compute_budget::ComputeBudgetInstruction;
use solana_sdk::pubkey;
use spl_associated_token_account::instruction;
use std::env;
use std::rc::Rc;
use std::str::FromStr;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;
use {
    solana_client::nonblocking::rpc_client::RpcClient,
    solana_sdk::{hash::Hash, transaction::Transaction},
};

const DUMMY_SEED: &[u8] = b"dummy";

// fn main() {
//     dotenv::dotenv().ok();
//     let intent_id = "Iyrw7c";
//     let token_in = "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB";
//     let auctioneer = "5zCZ3jk8EZnJyG7fhDqD6tmqiYTLZjik5HUpGMnHrZfC";
    
    
//     let private_key_bytes =
//     bs58::decode(env::var("SOLANA_KEYPAIR").expect("SOLANA_KEYPAIR must be set"))
//         .into_vec()
//         .expect("Failed to decode Base58 private key");

//     let wallet =
//         Rc::new(Keypair::from_bytes(&private_key_bytes).expect("Failed to create keypair"));

//     let auctioneer_state = Pubkey::find_program_address(&[b"auctioneer"], &bridge_escrow::ID).0;

//     let client = Client::new_with_options(
//         Cluster::Mainnet,
//         wallet.clone(),
//         CommitmentConfig::processed(),
//     );
    
//     user_cancel_intent(wallet, auctioneer_state, client, token_in, auctioneer, intent_id);
// }

pub fn user_cancel_intent(
    wallet: Option<Rc<Keypair>>,
    auctioneer_state: Option<Pubkey>,
    client: Option<Client<Rc<Keypair>>>,
    token_in: &str,
    auctioneer: &str,
    intent_id: &str,
) {
    println!("Testing: User Cancel Intent");

    
    let wallet = if wallet.is_some() { wallet.unwrap() } else{
        let private_key_bytes =
        bs58::decode(env::var("SOLANA_KEYPAIR").expect("SOLANA_KEYPAIR must be set"))
            .into_vec()
            .expect("Failed to decode Base58 private key");

        let wallet =
            Rc::new(Keypair::from_bytes(&private_key_bytes).expect("Failed to create keypair"));
        wallet
    };

    let auctioneer_state = if auctioneer_state.is_some() { auctioneer_state.unwrap() } else {
        Pubkey::find_program_address(&[b"auctioneer"], &bridge_escrow::ID).0
    };

    let client = if client.is_some() { client.unwrap() } else {
        Client::new_with_options(
            Cluster::Mainnet,
            wallet.clone(),
            CommitmentConfig::processed(),
        )
    };

    // Derive necessary accounts
    let user = wallet.pubkey();
    let user_token_in = get_associated_token_address(&user, &Pubkey::from_str(token_in).unwrap());
    // let user_token_in = get_associated_token_address(&user, &Pubkey::from_str("Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB").unwrap());
    let auctioneer_token_in = get_associated_token_address(&auctioneer_state, &Pubkey::from_str(token_in).unwrap());
    // let auctioneer_token_in = get_associated_token_address(&auctioneer_state, &Pubkey::from_str("Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB").unwrap());

    // Call the on_timeout method to cancel intent
    let program = client.program(bridge_escrow::ID);
    // let auctioneer = Pubkey::from_str("5zCZ3jk8EZnJyG7fhDqD6tmqiYTLZjik5HUpGMnHrZfC").unwrap();
    let auctioneer = Pubkey::from_str(auctioneer).unwrap();
    // let intent_id = String::from("Iyrw7c");
    let intent_id = String::from(intent_id);

    let sig = program
        .unwrap()
        .request()
        .instruction(ComputeBudgetInstruction::set_compute_unit_limit(1_000_000)) // Optional: Increase compute units if needed
        .accounts(bridge_escrow::accounts::OnTimeout {
            user: wallet.pubkey(),
            auctioneer_state,
            auctioneer: auctioneer,
            intent: Some(Pubkey::find_program_address(&[b"intent", intent_id.as_bytes()], &bridge_escrow::ID).0),
            // token_in: Some(Pubkey::from_str("Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB").unwrap()), // Modify if cross-chain
            token_in: Some(Pubkey::from_str(token_in).unwrap()), // Modify if cross-chain
            user_token_account: Some(user_token_in),
            escrow_token_account: Some(auctioneer_token_in),
            token_program: anchor_spl::token::ID,
            associated_token_program: anchor_spl::associated_token::ID,
            system_program: solana_program::system_program::ID,
        })
        .args(bridge_escrow::instruction::UserCancelIntent {
            intent_id: intent_id.clone(),
        })
        .payer(wallet.clone())
        .signer(&*wallet)
        .send_with_spinner_and_config(RpcSendTransactionConfig {
            skip_preflight: true,
            ..Default::default()
        })
        .unwrap();

    println!("User Cancel Intent executed successfully: {}", sig);
}
