pub mod solana_chain {
    use crate::broadcast;
    use crate::chains::json;
    use crate::ethereum::ethereum_chain::CrossChainMsgSolver;
    use anchor_client::solana_sdk::commitment_config::CommitmentConfig;
    use anchor_client::Cluster;
    use anyhow::Result;
    use base64;
    use base64::Engine;
    use borsh::BorshDeserialize;
    use bridge_escrow::events::{Event, StoreIntent};
    use bridge_escrow::Intent;
    use futures::{SinkExt, StreamExt};
    use reqwest::blocking::Client;
    use serde::{Deserialize, Serialize};
    use solana_client::rpc_config::RpcSendTransactionConfig;
    use solana_sdk::pubkey::Pubkey;
    use solana_sdk::signature::{Keypair, Signer};
    use solana_transaction_status::EncodedConfirmedTransactionWithStatusMeta;
    use spl_associated_token_account::get_associated_token_address;
    use std::env;
    use std::str::FromStr;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;
    use std::thread;
    use std::thread::sleep;
    use std::time::Duration;
    use tokio_tungstenite::connect_async;
    use tokio_tungstenite::tungstenite::protocol::Message;

    static SOLANA_BLOCK_NUMBER: AtomicU64 = AtomicU64::new(0);
    static MANTIS_BLOCK_NUMBER: AtomicU64 = AtomicU64::new(0);

    #[derive(Debug, Serialize, Deserialize, Default)]
    pub struct Param {
        commitment: String,
        #[allow(non_snake_case)]
        #[serde(rename = "maxSupportedTransactionVersion")]
        max_sup_ver: u16,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct Payload {
        jsonrpc: String,
        id: u64,
        method: String,
        params: (String, Param),
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct RpcResponse {
        jsonrpc: String,
        id: u64,
        result: EncodedConfirmedTransactionWithStatusMeta,
    }

    #[derive(Debug, Serialize, Deserialize)]
    struct LogData {
        tx_hash: String,
        intent_id: String,
        params: Vec<String>,
    }

    #[derive(Serialize)]
    #[allow(dead_code)]
    struct Payload2 {
        jsonrpc: String,
        id: u8,
        method: String,
    }

    #[derive(Deserialize)]
    struct RpcResponse2 {
        #[allow(dead_code)]
        jsonrpc: String,
        #[allow(dead_code)]
        id: u8,
        #[allow(dead_code)]
        result: u64,
    }

    pub async fn get_current_block_number_solana(rpc_url: &str) {
        let payload = Payload2 {
            jsonrpc: "2.0".to_string(),
            id: 1,
            method: "getSlot".to_string(),
        };

        let client = Client::new();

        loop {
            match client
                .post(rpc_url)
                .json(&payload)
                .send()
                .map_err(|e| e.to_string())
            {
                Ok(response) => match response.json::<RpcResponse2>().map_err(|e| e.to_string()) {
                    Ok(res) => {
                        SOLANA_BLOCK_NUMBER.store(res.result, Ordering::SeqCst);
                        break;
                    }
                    Err(err) => {
                        eprintln!("Failed to parse JSON response: {}", err);
                        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                    }
                },
                Err(err) => {
                    eprintln!("Failed to send request: {}", err);
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                }
            }
        }
    }

    pub async fn get_current_block_number_mantis(rpc_url: &str) {
        let payload = Payload2 {
            jsonrpc: "2.0".to_string(),
            id: 1,
            method: "getSlot".to_string(),
        };

        let client = Client::new();

        loop {
            match client
                .post(rpc_url)
                .json(&payload)
                .send()
                .map_err(|e| e.to_string())
            {
                Ok(response) => match response.json::<RpcResponse2>().map_err(|e| e.to_string()) {
                    Ok(res) => {
                        MANTIS_BLOCK_NUMBER.store(res.result, Ordering::SeqCst);
                        break;
                    }
                    Err(err) => {
                        eprintln!("Failed to parse JSON response: {}", err);
                        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                    }
                },
                Err(err) => {
                    eprintln!("Failed to send request: {}", err);
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                }
            }
        }
    }

    pub async fn solana_update_intent(
        intent_id: &str,
        amount_out: &str,
        winner_solver: &str,
        program_id: Pubkey,
        rpc_url: String,
    ) -> Result<(), String> {
        let solana_keypair = env::var("SOLANA_KEYPAIR")
            .map_err(|e| format!("Failed to read SOLANA_KEYPAIR from environment: {}", e))?;

        let auctioneer = Arc::new(Keypair::from_base58_string(&solana_keypair));
        let auctioneer_state = Pubkey::find_program_address(&[b"auctioneer"], &program_id).0;

        let auctioneer_clone = Arc::clone(&auctioneer);
        let intent_id = intent_id.to_string();
        let amount_out = amount_out.to_string();
        let winner_solver = winner_solver.to_string();

        let handle = thread::spawn(move || {
            let client = anchor_client::Client::new_with_options(
                Cluster::Custom(rpc_url.clone(), rpc_url),
                auctioneer_clone.clone(),
                CommitmentConfig::processed(),
            );

            let program = client.program(program_id).unwrap();

            let intent_state =
                Pubkey::find_program_address(&[b"intent", intent_id.as_bytes()], &program.id()).0;

            // Only auctioneer should be able to call this function
            let result = program
                .request()
                .accounts(bridge_escrow::accounts::UpdateAuctionData {
                    authority: auctioneer.pubkey(), // Must be auctioneer
                    auctioneer: auctioneer_state,
                    intent: intent_state,
                })
                .args(bridge_escrow::instruction::UpdateAuctionData {
                    intent_id: intent_id.clone(),
                    amount_out: amount_out.clone().to_string(),
                    winner_solver: winner_solver.to_string(),
                })
                .payer(auctioneer.clone())
                .signer(&*auctioneer)
                .send_with_spinner_and_config(RpcSendTransactionConfig {
                    skip_preflight: true,
                    ..RpcSendTransactionConfig::default()
                });

            match result {
                Ok(_) => Ok(()),
                Err(e) => Err(format!("Failed to send transaction: {}", e)),
            }
        });

        handle
            .join()
            .map_err(|e| format!("Thread panicked: {:?}", e))?
    }

    pub async fn solana_listening(tx: Arc<broadcast::Sender<Message>>) -> Result<(), String> {
        //todo double check where to get the auctioneer address.
        let auctioneer = "5zCZ3jk8EZnJyG7fhDqD6tmqiYTLZjik5HUpGMnHrZfC";
        let auctioneer_state = Pubkey::find_program_address(&[b"auctioneer"], &bridge_escrow::ID).0;
        loop {
            let ws_url =
                "ws://mainnet.helius-rpc.com/?api-key=5ae782d8-6bf6-489c-b6df-ef7e6289e193";
            let (ws_stream, _) = connect_async(ws_url)
                .await
                .map_err(|e| format!("Failed to connect: {}", e))?;
            let (mut ws_sender, mut ws_receiver) = ws_stream.split();

            let subscription_msg = json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "logsSubscribe",
                "params": [
                    { "mentions": [bridge_escrow::ID.to_string()] },
                    { "commitment": "finalized" }
                ]
            });

            ws_sender
                .send(Message::Text(subscription_msg.to_string()))
                .await
                .map_err(|e| format!("Failed to send subscription request: {}", e))?;

            let mut rep_msg = String::default();
            while let Some(message) = ws_receiver.next().await {
                match message {
                    Ok(Message::Text(text)) => {
                        //println!("MSG: {text}");
                        if let Some(logs) = extract_logs(&text) {
                            for log in logs.iter().rev() {
                                if log.contains("Program data:") && &log.to_string() != &rep_msg && rep_msg.len() != 114 && log.len() > 15 {
                                    if let Ok(intent) = decode_event(log.to_string()).await {
                                        rep_msg = log.clone().to_string();

                                        let intent = intent.clone();

                                        let current_time = std::time::SystemTime::now()
                                        .duration_since(std::time::UNIX_EPOCH)
                                        .unwrap()
                                        .as_secs();
                                        
                                        thread::spawn(move || {
                                            if intent.timeout_timestamp_in_sec > current_time {
                                                thread::sleep(Duration::from_secs(intent.timeout_timestamp_in_sec - current_time));
                                            }
                                            crate::solana_cancel_intent::user_cancel_intent(
                                                None,
                                                Some(auctioneer_state),
                                                None,
                                                &intent.token_in.to_string(),
                                                auctioneer,
                                                &intent.intent_id,
                                            );
                                        });
                                        
                                    }

                                    break;
                                }
                            }
                        }
                    }
                    Ok(Message::Close(_)) => {
                        println!("WebSocket connection closed");
                        break;
                    }
                    Err(_) => {
                        // return Err(format!("Error receiving message: {}", e));
                    }
                    _ => {}
                }
            }
        }
    }

    fn extract_logs(message: &str) -> Option<Vec<String>> {
        let parsed: serde_json::Value = serde_json::from_str(message).ok()?;

        parsed["params"]["result"]["value"]["logs"]
            .as_array()
            .map(|logs| {
                logs.iter()
                    .filter_map(|log| log.as_str().map(String::from))
                    .collect()
            })
    }

    pub fn get_events_from_logs(logs: Vec<String>) -> (Vec<StoreIntent>, u64) {
        let serialized_events: Vec<&str> = logs
            .iter()
            .filter_map(|log| {
                if log.starts_with("Program data: ") {
                    Some(log.strip_prefix("Program data: ").unwrap())
                } else {
                    None
                }
            })
            .collect();

        let height_str = logs
            .iter()
            .find_map(|log| {
                if log.starts_with("Program log: Current Block height ") {
                    Some(
                        log.strip_prefix("Program log: Current Block height ")
                            .unwrap(),
                    )
                } else {
                    None
                }
            })
            .map_or("0", |height| height);

        let height = height_str.parse::<u64>().unwrap();

        let events: Vec<StoreIntent> = serialized_events
            .iter()
            .filter_map(|event| {
                let decoded_event = base64::prelude::BASE64_STANDARD.decode(event).ok()?;
                let decoded_event: Event = BorshDeserialize::try_from_slice(&decoded_event).ok()?;

                if let Event::StoreIntent(escrow_funds_event) = decoded_event {
                    Some(escrow_funds_event)
                } else {
                    None
                }
            })
            .collect();

        (events, height)
    }
    
    pub async fn decode_event(log: String) -> Result<Intent, String> {
        // Extract events from the log
        sleep(Duration::from_millis(100));
        let (eves, _height) = get_events_from_logs(vec![log]);
    
        // Check if there are events
        if eves.is_empty() {
            return Err("No events found".to_string());
        }
    
        let event = &eves[0];

        // Determine destination chain
        let dst_chain = if event.intent.user_out.len() > 42 {
            "solana"
        } else {
            "ethereum"
        };

        let intent = event.intent.clone();
        return Ok(intent);
        
    
        
    
        // Create intent JSON
        // let intent = json!({
        //     "function_name": "swap",
        //     "src_chain": "solana",
        //     "dst_chain": dst_chain,
        //     "inputs": {
        //         "SwapTransfer": {
        //             "token_in": &event.intent.token_in.to_string(),
        //             "amount_in": &event.intent.amount_in.to_string(),
        //             "src_chain_user": &event.intent.user_in.to_string(),
        //             "timeout": &event.intent.timeout_timestamp_in_sec.to_string()
        //         }
        //     },
        //     "outputs": {
        //         "SwapTransfer": {
        //             "token_out": &event.intent.token_out,
        //             "amount_out": &event.intent.amount_out,
        //             "dst_chain_user": &event.intent.user_out
        //         }
        //     }
        // });
    
        // // Deserialize intent JSON into PostIntentInfo
        // let intent_info: PostIntentInfo = match serde_json::from_value(intent.clone()) {
        //     Ok(info) => info,
        //     Err(e) => return Err(format!("Failed to parse intent JSON: {}", e)),
        // };
    
        // // Insert intent into INTENTS map
        // {
        //     let mut intents = INTENTS.write().await;
        //     intents.insert(event.intent.intent_id.clone(), intent_info);
        //     drop(intents);
        // }

        // // start auction
        // let intent_id_clone = event.intent.intent_id.clone();
        // tokio::spawn(async move {
        //     auction(&intent_id_clone).await;
        // });
    
        // // Return success response as a JSON string
        // let response = json!({
        //     "code": 1,
        //     "msg": {
        //         "intent_id": event.intent.intent_id,
        //         "intent": intent,
        //     }
        // });
    
        // Ok(response.to_string())
    }
    
    pub fn solana_on_receive_transfer(
        memo: String,
        event: CrossChainMsgSolver,
        program_id: Pubkey,
        rpc_url: String
    ) {
            // let solana_keypair = env::var("SOLANA_KEYPAIR")
            // .map_err(|e| format!("Failed to read SOLANA_KEYPAIR from environment: {}", e)).unwrap();

            // let auctioneer = Arc::new(Keypair::from_base58_string(&solana_keypair));
            // let auctioneer_state = Pubkey::find_program_address(&[b"auctioneer"], &program_id).0;

            // let client = anchor_client::Client::new_with_options(
            //     Cluster::Custom(rpc_url.clone(), rpc_url),
            //     auctioneer.clone(),
            //     CommitmentConfig::processed(),
            // );

            // let program = client.program(bridge_escrow::ID);

            // let intent_state =
            //     Pubkey::find_program_address(&[b"intent", event.intentId.to_string().as_bytes()], &bridge_escrow::ID).0;

            // let escrow_token_account = get_associated_token_address(&auctioneer_state, &Pubkey::from_str(&event.token).unwrap());
            // let solver_token_account = get_associated_token_address(&Pubkey::from_str(&event.winnerSolver).unwrap(), &Pubkey::from_str(&event.token).unwrap());

            // program
            //     .unwrap()
            //     .request()
            //     // Add compute unit limits if necessary
            //     // .instruction(ComputeBudgetInstruction::set_compute_unit_limit(1_000_000))
            //     .accounts(bridge_escrow::accounts::ReceiveTransferContext {
            //         authority: auctioneer.pubkey(),
            //         auctioneer_state,
            //         token_mint: Pubkey::from_str(&event.token).unwrap(),
            //         escrow_token_account,
            //         solver_token_account,
            //         instruction: solana_program::sysvar::instructions::ID.into(),
            //         token_program: anchor_spl::token::ID,
            //         intent: intent_state,
            //     })
            //     .args(bridge_escrow::instruction::OnReceiveTransfer { intent_id: event.intentId.to_string(), memo })
            //     .payer(auctioneer.clone())
            //     .signer(&*auctioneer)
            //     .send_with_spinner_and_config(solana_client::rpc_config::RpcSendTransactionConfig {
            //         skip_preflight: true,
            //         ..Default::default()
            //     })
            //     .expect("Transaction failed");
    }
}
