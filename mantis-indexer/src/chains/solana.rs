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
    use serde_json::Value;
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

    pub async fn solana_listening(tx: Arc<broadcast::Sender<Message>>) -> Result<(), String> {
        //todo double check where to get the auctioneer address.
        let auctioneer = "5zCZ3jk8EZnJyG7fhDqD6tmqiYTLZjik5HUpGMnHrZfC";
        let auctioneer_state = Pubkey::find_program_address(&[b"auctioneer"], &bridge_escrow::ID).0;
        let connection = &mut crate::utils::establish_connection();
        loop {
            println!("Listening for Solana events in loop");
            let ws_url =
                "ws://mainnet.helius-rpc.com/?api-key=66e40465-1f5b-4fb0-a84b-2175801a5ac4";
            log::warn!("Connecting to Solana websocket at {}", ws_url);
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
                println!("Listening for Solana events in while loop");
                match message {
                    Ok(Message::Text(text)) => {
                        if let Some(logs) = extract_logs(&text) {
                            for log in logs.iter().rev() {
                                if log.contains("Program data:") && &log.to_string() != &rep_msg && rep_msg.len() != 114 && log.len() > 15 {
                                    let events = get_events_from_logs(vec![log.to_string()]);

                                    let parsed: Result<Value, _> = serde_json::from_str(&text);

                                    
                                    let mut transaction_hash = text.to_string();
                                    if let Ok(parsed) = parsed{
                                        if let Some(signature) = parsed
                                        .get("params")
                                        .and_then(|params| params.get("result"))
                                        .and_then(|result| result.get("value"))
                                        .and_then(|value| value.get("signature"))
                                        .and_then(|sig| sig.as_str())
                                        {
                                            transaction_hash = signature.to_string();
                                        }
                                        else{
                                            print!("Failed to get transaction signature");
                                            print!("Text: {:?}", text);
                                            log::error!("Failed to get transaction signature");
                                            log::error!("Text: {:?}", text);
                                        }
                                    }
                                    else {
                                        print!("Failed to parse JSON");
                                        print!("Text: {:?}", text);
                                        log::error!("Failed to parse JSON");
                                        log::error!("Text: {:?}", text);
                                    }
                                    
                                    // let transaction_hash = log.split("Transaction Signature: ").collect::<Vec<&str>>()[1].to_string();
                                    crate::utils::store_solana_events(events.0, connection, transaction_hash).await;
                                    continue;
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

    pub fn get_events_from_logs(logs: Vec<String>) -> (Vec<bridge_escrow::events::Event>, u64) {
        sleep(Duration::from_millis(100));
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

        let events: Vec<bridge_escrow::events::Event> = serialized_events
            .iter()
            .filter_map(|event| {
                let decoded_event = base64::prelude::BASE64_STANDARD.decode(event);
                if let Ok(decoded_event) = decoded_event {
                    let decoded_event: Result<bridge_escrow::events::Event, String> =
                        borsh::BorshDeserialize::try_from_slice(&decoded_event).map_err(|e| {
                            e.to_string()
                        });
                    if let Ok(decoded_event) = decoded_event {
                        return Some(decoded_event);
                    }
                }
                None
            })
            .collect();

        (events, height)
    }
    
    // pub async fn decode_event(log: String) -> Result<Intent, String> {
    //     // Extract events from the log
    //     sleep(Duration::from_millis(100));
    //     let (eves, _height) = get_events_from_logs(vec![log]);
    
    //     // Check if there are events
    //     if eves.is_empty() {
    //         return Err("No events found".to_string());
    //     }
    
    //     let event = &eves[0];
        
    //     let intent = event.intent.clone();
    //     return Ok(intent);
    // }
}
