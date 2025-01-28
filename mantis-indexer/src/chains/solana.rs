pub mod solana_chain {
    use crate::broadcast;
    use crate::chains::json;
    use crate::ethereum::ethereum_chain::CrossChainMsgSolver;
    use crate::utils::OnCancelIntentEvent;
    use actix_web::rt::System;
    use anchor_client::solana_sdk::commitment_config::CommitmentConfig;
    use anchor_client::Cluster;
    use anyhow::Result;
    use base64;
    use base64::Engine;
    use borsh::BorshDeserialize;
    use bridge_escrow::events::{Event, StoreIntent};
    use bridge_escrow::Intent;
    use futures::{SinkExt, StreamExt};
    use log::{debug, error, info, trace};
    use reqwest::blocking::Client;
    use serde::{Deserialize, Serialize};
    use serde_json::Value;
    use solana_client::nonblocking::rpc_client::RpcClient;
    use solana_client::rpc_config::{RpcSendTransactionConfig, RpcTransactionConfig};
    use solana_sdk::commitment_config::CommitmentLevel;
    use solana_sdk::pubkey::Pubkey;
    use solana_sdk::signature::{Keypair, Signature, Signer};
    use solana_sdk::transaction::VersionedTransaction;
    use solana_transaction_status::{
        EncodedConfirmedTransactionWithStatusMeta, EncodedTransaction, TransactionBinaryEncoding,
    };
    use spl_associated_token_account::get_associated_token_address;
    use std::env;
    use std::str::FromStr;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;
    use std::thread;
    use std::thread::sleep;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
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
                        error!("Failed to parse JSON response: {}", err);
                        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                    }
                },
                Err(err) => {
                    error!("Failed to send request: {}", err);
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
                        error!("Failed to parse JSON response: {}", err);
                        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                    }
                },
                Err(err) => {
                    error!("Failed to send request: {}", err);
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                }
            }
        }
    }

    pub enum BridgeInstruction {
        UserCancelIntent(bridge_escrow::instruction::UserCancelIntent),
    }

    async fn query_and_parse_transactions(
        sig: &str,
        rpc_client: &RpcClient,
    ) -> Result<Vec<BridgeInstruction>> {
        info!("Loading tx {sig}");
        let sig = Signature::from_str(sig)?;
        let tx = rpc_client
            .get_transaction_with_config(
                &sig,
                RpcTransactionConfig {
                    encoding: Some(solana_transaction_status::UiTransactionEncoding::Base64),
                    commitment: Some(CommitmentConfig {
                        commitment: CommitmentLevel::Confirmed,
                    }),
                    max_supported_transaction_version: Some(0),
                },
            )
            .await?;
        let meta = tx.transaction.meta.as_ref().unwrap();
        if let Some(err) = &meta.err {
            info!("Transaction failed: {err:?}");
            return Ok(vec![]);
        }
        let EncodedTransaction::Binary(data, TransactionBinaryEncoding::Base64) =
            tx.transaction.transaction
        else {
            unreachable!()
        };
        let decoded = base64::decode(data)?;
        let tx_decoded = bincode::deserialize::<VersionedTransaction>(&decoded)?;
        let account_keys = tx_decoded.message.static_account_keys();

        let parsed_ixs = tx_decoded
            .message
            .instructions()
            .iter()
            .filter_map(|ix| {
                let instruction_program_id = account_keys[ix.program_id_index as usize];
                if instruction_program_id != bridge_escrow::ID {
                    return None;
                }

                let mut ix_data: &[u8] = &ix.data;
                let sighash: [u8; 8] = {
                    let mut sighash: [u8; 8] = [0; 8];
                    sighash.copy_from_slice(&ix_data[..8]);
                    ix_data = &ix_data[8..];
                    sighash
                };
                use anchor_lang::Discriminator;
                match sighash {
                    bridge_escrow::instruction::UserCancelIntent::DISCRIMINATOR => {
                        let result =
                            bridge_escrow::instruction::UserCancelIntent::try_from_slice(ix_data)
                                .unwrap();
                        Some(BridgeInstruction::UserCancelIntent(result))
                    }
                    _ => None,
                }
            })
            .collect();
        Ok(parsed_ixs)
    }

    pub async fn solana_listening() -> Result<(), String> {
        //todo double check where to get the auctioneer address.
        let auctioneer = "5zCZ3jk8EZnJyG7fhDqD6tmqiYTLZjik5HUpGMnHrZfC";
        let auctioneer_state = Pubkey::find_program_address(&[b"auctioneer"], &bridge_escrow::ID).0;
        let connection = &mut crate::utils::establish_connection();
        let ws_url = "wss://cosmopolitanism-saltwort-wclzzpyvrk-dedicated.helius-rpc.com/?api-key=21ddfc65-32a5-4870-9654-078d9cfd75db";
        let http_url = ws_url
            .replacen("wss://", "https://", 1)
            .replacen("ws://", "http://", 1);
        let rpc_client = RpcClient::new_with_timeouts_and_commitment(
            http_url,
            Duration::from_secs(15),
            CommitmentConfig {
                commitment: CommitmentLevel::Processed,
            },
            Duration::from_secs(15),
        );
        loop {
            info!("Listening for Solana events in loop");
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
                    { "commitment": "processed" }
                ]
            });

            ws_sender
                .send(Message::Text(subscription_msg.to_string()))
                .await
                .map_err(|e| format!("Failed to send subscription request: {}", e))?;

            while let Some(message) = ws_receiver.next().await {
                info!("Listening for Solana events in while loop");
                match message {
                    Ok(Message::Text(text)) => {
                        debug!("Received message text: {text}");
                        let Ok(logs) = extract_logs(&text) else {
                            continue;
                        };
                        let parsed: Result<Value, _> = serde_json::from_str(&text);
                        let mut transaction_hash = text.to_string();
                        if let Ok(parsed) = parsed {
                            if let Some(signature) = parsed
                                .get("params")
                                .and_then(|params| params.get("result"))
                                .and_then(|result| result.get("value"))
                                .and_then(|value| value.get("signature"))
                                .and_then(|sig| sig.as_str())
                            {
                                transaction_hash = signature.to_string();
                            } else {
                                log::error!("Failed to get transaction signature");
                                log::error!("Text: {}", text);
                                continue;
                            }
                        } else {
                            log::error!("Failed to parse JSON");
                            log::error!("Text: {}", text);
                            continue;
                        }

                        for log in logs.iter().rev() {
                            if log.contains("Program data:") && log.len() > 15 {
                                let events = get_events_from_logs(vec![log.to_string()]);
                                crate::utils::store_solana_events(
                                    events
                                        .0
                                        .into_iter()
                                        .map(crate::utils::Event::Contract)
                                        .collect(),
                                    connection,
                                    &transaction_hash,
                                )
                                .await;
                            }
                        }

                        tokio::time::sleep(Duration::from_secs(5)).await;
                        let mut instructions = match query_and_parse_transactions(
                            &transaction_hash,
                            &rpc_client,
                        )
                        .await
                        {
                            Ok(v) => v,
                            Err(e) => {
                                error!("Failed to query and parse transactions: {}", e);
                                continue;
                            }
                        };
                        let parsed_events = instructions
                            .into_iter()
                            .map(|ix| {
                                match ix {
                                    BridgeInstruction::UserCancelIntent(ix) => {
                                        let intent_id = ix.intent_id;
                                        let tx_time = SystemTime::now()
                                            .duration_since(UNIX_EPOCH)
                                            .unwrap()
                                            .as_secs()
                                            as _; // TODO: use real tx time
                                        crate::utils::Event::Parsed(
                                            crate::utils::ParsedEvent::OnCancelIntent(
                                                OnCancelIntentEvent { intent_id, tx_time },
                                            ),
                                        )
                                    }
                                }
                            })
                            .collect::<Vec<_>>();
                        crate::utils::store_solana_events(
                            parsed_events,
                            connection,
                            &transaction_hash,
                        )
                        .await;
                    }
                    Ok(Message::Close(_)) => {
                        info!("WebSocket connection closed");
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

    fn extract_logs(message: &str) -> anyhow::Result<Vec<String>> {
        let parsed: serde_json::Value = serde_json::from_str(message)?;

        let value = &parsed["params"]["result"]["value"];
        let logs = value["logs"]
            .as_array()
            .map(|logs| {
                logs.iter()
                    .filter_map(|log| log.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        Ok(logs)
    }

    pub fn get_events_from_logs(logs: Vec<String>) -> (Vec<Event>, u64) {
        sleep(Duration::from_millis(100));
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

        let events: Vec<bridge_escrow::events::Event> = serialized_events
            .iter()
            .filter_map(|event| {
                let decoded_event = base64::prelude::BASE64_STANDARD.decode(event);
                if let Ok(decoded_event) = decoded_event {
                    let decoded_event: Result<bridge_escrow::events::Event, String> =
                        borsh::BorshDeserialize::try_from_slice(&decoded_event)
                            .map_err(|e| e.to_string());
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
