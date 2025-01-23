pub mod ethereum_chain {
    use crate::broadcast;
    use crate::chains::json;
    use crate::chains::Value;
    use crate::env;
    use crate::models::SolanaEthIntents;
    use crate::utils::store_eth_event;
    use crate::utils::store_eth_event_cross_chain_msg_solver;
    use crate::utils::store_eth_event_cross_chain_msg_user;
    use crate::utils::update_eth_event;
    use crate::utils::update_eth_event_send_funds_to_user_event;
    use crate::ESCROW_SC_ETHEREUM;
    use crate::ESCROW_SC_SOLANA;
    use alloy_primitives::hex;
    use alloy_primitives::{Log, B256};
    use alloy_sol_types::sol;
    use alloy_sol_types::SolEvent;
    use bridge_escrow::events::SendFundsToUserCrossChain;
    use ethers::prelude::abigen;
    use ethers::prelude::*;
    use ethers::utils::hash_message;
    use solana_sdk::pubkey::Pubkey;
    use std::convert::TryFrom;
    use std::str::FromStr;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;
    use std::thread;
    use std::time;
    use tokio::time::sleep;
    use tokio::time::Duration;
    use tokio_tungstenite::tungstenite::protocol::Message;

    static ETHEREUM_BLOCK_NUMBER: AtomicU64 = AtomicU64::new(0);

    // const CROSS_CHAIN_MSG_SOLVER: &str = "bbb1eab7a637e53a5470d2cf2921ff7b00ed49cca1d5ee21bea32074e0a58287";
    // const CROSS_CHAIN_MSG_USER: &str = "bbb1eab7a637e53a5470d2cf2921ff7b00ed49cca1d5ee21bea32074e0a58287";
    // const FUNDS_ESCROWED: &str = "bbb1eab7a637e53a5470d2cf2921ff7b00ed49cca1d5ee21bea32074e0a58287";
    // const UPDATE_INTENT: &str = "bbb1eab7a637e53a5470d2cf2921ff7b00ed49cca1d5ee21bea32074e0a58287";
    // const SEND_FUNDS_TO_USER_EVENT: &str = "bbb1eab7a637e53a5470d2cf2921ff7b00ed49cca1d5ee21bea32074e0a58287";
    // const ON_RECEIVE_TRANSFER_USER: &str = "bbb1eab7a637e53a5470d2cf2921ff7b00ed49cca1d5ee21bea32074e0a58287";
    // const ON_RECEIVE_TRANSFER_SOLVER: &str = "bbb1eab7a637e53a5470d2cf2921ff7b00ed49cca1d5ee21bea32074e0a58287";

    sol! {
        #[derive(Debug)]
        event CrossChainMsgSolver(string intentId, string winnerSolver, string token, address user, uint amount);
        #[derive(Debug)]
        event CrossChainMsgUser(uint intentId);
        #[derive(Debug)]
        event FundsEscrowed(uint intentId);
        #[derive(Debug)]
        event UpdateIntent(uint intentId);
        #[derive(Debug)]
        event SendFundsToUserEvent(uint intent_id, string winnerSolver, address tokenIn, uint amountIn, string tokenOut, string dstUser, uint256 amountOut);
        #[derive(Debug)]
        event OnReceiveTransferUser(string intent_id, address token, address user, uint amount);
        #[derive(Debug)]
        event OnReceiveTransferSolver(string intent_id, address amoiunt, string solver, uint amount);
    }

    abigen!(
        ERC20,
        r#"[{
            "constant": false,
            "inputs": [
                { "name": "_to", "type": "address" },
                { "name": "_value", "type": "uint256" }
            ],
            "name": "transfer",
            "outputs": [{ "name": "", "type": "bool" }],
            "type": "function"
        }]"#
    );

    abigen!(
        Escrow,
        r#"[{
            "inputs": [
                { "internalType": "uint256", "name": "intentId", "type": "uint256" },
                { "internalType": "uint256", "name": "amountOut", "type": "uint256" },
                { "internalType": "string", "name": "winnerSolver", "type": "string" }
            ],
            "name": "updateAuctionData",
            "outputs": [],
            "stateMutability": "nonpayable",
            "type": "function"
        },
        {
            "inputs": [
                {
                    "internalType": "string",
                    "name": "intentId",
                    "type": "string"
                },
                {
                    "internalType": "bool",
                    "name": "singleDomain",
                    "type": "bool"
                },
                {
                    "internalType": "string[]",
                    "name": "accounts",
                    "type": "string[]"
                }
            ],
            "name": "userCancelIntent",
            "outputs": [],
            "stateMutability": "payable",
            "type": "function"
        },
        {
            "constant": true,
            "inputs": [
                { "name": "intentId", "type": "uint256" }
            ],
            "name": "getIntentInfo",
            "outputs": [
                {
                    "components": [
                        { "name": "tokenIn", "type": "address" },
                        { "name": "amountIn", "type": "uint256" },
                        { "name": "srcUser", "type": "address" },
                        { "name": "tokenOut", "type": "string" },
                        { "name": "amountOut", "type": "uint256" },
                        { "name": "dstUser", "type": "string" },
                        { "name": "winnerSolver", "type": "string" },
                        { "name": "timeout", "type": "uint256" }
                    ],
                    "name": "",
                    "type": "tuple"
                }
            ],
            "stateMutability": "view",
            "type": "function"
        }]"#,
    );

    struct IntentInfo {
        token_in: Address,
        amount_in: U256,
        src_user: Address,
        token_out: String,
        amount_out: U256,
        dst_user: String,
        winner_solver: String,
        timeout: U256,
    }

    pub async fn ethereum_cancel_intent(
        provider_url: &str,
        private_key: &str,
        contract_address: &str,
        intent_id: &str,
        single_domain: bool,
        accounts: Vec<String>,
    ) -> Result<TransactionReceipt, String> {
        // Create the provider
        let provider = Provider::<Http>::try_from(provider_url).map_err(|e| {
            let err_msg = format!("Failed to create provider: {}", e);
            error!("{}", err_msg);
            err_msg
        })?;
        let provider = Arc::new(provider);

        // Parse the private key and create the wallet
        let wallet: LocalWallet = private_key.parse().map_err(|e| {
            let err_msg = format!("Failed to parse private key: {}", e);
            error!("{}", err_msg);
            err_msg
        })?;
        let wallet = wallet.with_chain_id(1u64); // Mainnet
        let wallet = Arc::new(SignerMiddleware::new(provider.clone(), wallet));

        // Parse contract address
        let contract_address = contract_address.parse::<Address>().map_err(|e| {
            let err_msg = format!("Failed to parse contract address: {}", e);
            error!("{}", err_msg);
            err_msg
        })?;
        let contract = Escrow::new(contract_address, wallet.clone());

        let str_accounts = accounts.clone().join(", ");

        // Store the intent and send the transaction
        let contract = contract.user_cancel_intent(intent_id.to_string(), single_domain, accounts);

        info!("cancel: {intent_id}, {single_domain}, {str_accounts}");

        let pending_tx = contract.send();
        let tx = pending_tx.await.map_err(|e| {
            let err_msg = format!("Failed to send transaction: {}", e);
            error!("{}", err_msg);
            err_msg
        })?;

        // Await transaction receipt
        let receipt: TransactionReceipt = tx
            .await
            .map_err(|e| {
                let err_msg = format!("Transaction receipt awaiting failed: {}", e);
                error!("{}", err_msg);
                err_msg
            })?
            .ok_or_else(|| "Transaction failed or not found".to_string())?;

        Ok(receipt)
    }

    pub async fn get_current_block_number_ethereum(rpc_url: &str) -> Result<(), String> {
        // Create the provider, handling any errors that may occur
        let provider = Provider::<Http>::try_from(rpc_url).map_err(|e| {
            let err_msg = format!("Failed to create provider: {}", e);
            error!("{}", err_msg);
            err_msg
        })?;

        loop {
            match provider.get_block_number().await {
                Ok(res) => {
                    // Store the block number safely
                    ETHEREUM_BLOCK_NUMBER.store(res.as_u64(), Ordering::SeqCst);
                    break;
                }
                Err(e) => {
                    // Log the error and retry after a delay
                    error!("Failed to get block number: {}", e);
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                }
            }
        }

        Ok(())
    }

    use futures::stream::StreamExt;
    use log::{error, info};

    pub async fn ethereum_listening() -> Result<(), String> {
        info!("Starting Ethereum listener");
        let connection = &mut crate::utils::establish_connection();
        let rpc_url = env::var("ETHEREUM_RPC")
            .map_err(|e| format!("Failed to get ETHEREUM_RPC environment variable: {}", e))?;
        let ws_url = rpc_url.replace("https", "wss");

        let provider_ws = Ws::connect(&ws_url)
            .await
            .map_err(|e| format!("Failed to connect to WebSocket: {}", e))
            .map(Provider::new)?;

        let mut stream = provider_ws
            .subscribe_blocks()
            .await
            .map_err(|e| format!("Failed to subscribe to blocks: {}", e))?;

        let provider =
            Provider::<Http>::try_from(env::var("ETHEREUM_RPC").expect("ETHEREUM_RPC must be set"))
                .unwrap();
        let client = Arc::new(provider);

        while let Some(block) = stream.next().await {
            if let Some(number) = block.number {
                let mut filter = Filter::new().select(BlockNumber::Number(number.into()));
                filter.topics = [
                    Some(ValueOrArray::Array(vec![
                        Some(
                            hex!(
                                "bbb1eab7a637e53a5470d2cf2921ff7b00ed49cca1d5ee21bea32074e0a58287"
                            )
                            .into(),
                        ),
                        Some(
                            hex!(
                                "fd13724b7777811248500abdeb67b68ca991ee30231bab21126eb5eba390a93c"
                            )
                            .into(),
                        ),
                        Some(
                            hex!(
                                "7d56367b8da0168084b65de64e783686a3a2548a35e771284b5fce7a83e94a61"
                            )
                            .into(),
                        ),
                        Some(
                            hex!(
                                "69c400fdb055bc268056963cf3efc35481c65b0e50e39407d150445360cae82d"
                            )
                            .into(),
                        ),
                        Some(
                            hex!(
                                "b79edb1ec94e22231f70dbcaea4d2a07653a451ed3acd092a3a52f728466538e"
                            )
                            .into(),
                        ),
                    ])),
                    None,
                    None,
                    None,
                ];

                match provider_ws.get_logs(&filter).await {
                    Ok(logs) => {
                        for log in logs {
                            let data_string = format!("{}", log.data);
                            let data = data_string[2..].to_string();
                            let topics = log.topics.clone();
                            let tx_hash = log.transaction_hash.unwrap();

                            if let Some(topic) = topics.get(0) {
                                fn fetch_event<T: SolEvent>(
                                    topic: &H256,
                                    data: String,
                                    topic_str: &str,
                                    from_str: &str,
                                ) -> Result<Option<T>, String> {
                                    info!("topic: {:?}", topic);
                                    if topic
                                        != &H256::from_str(topic_str)
                                            .map_err(|e| format!("Failed to parse H256: {}", e))?
                                    {
                                        return Ok(None);
                                    }
                                    let log = Log::new(
                                        vec![B256::from_str(from_str).unwrap()],
                                        hex::decode(data).unwrap().into(),
                                    )
                                    .unwrap();
                                    let event = T::decode_log_object(&log, true).map_err(|e| {
                                        format!("Failed to decode log object: {}", e)
                                    })?;
                                    Ok(Some(event))
                                }

                                info!("topic: {:?}", topic);

                                if let Some(topic) = topics.get(0) {
                                    if topic == &H256::from_str(
                                        "bbb1eab7a637e53a5470d2cf2921ff7b00ed49cca1d5ee21bea32074e0a58287",
                                    )
                                    .map_err(|e| format!("Failed to parse H256: {}", e))?
                                    {
                                        let log = Log::new(vec![
                                            B256::from_str("0xbbb1eab7a637e53a5470d2cf2921ff7b00ed49cca1d5ee21bea32074e0a58287").unwrap()
                                         ],
                                            hex::decode(data.clone()).unwrap().into()
                                         ).unwrap();
                                        let event = FundsEscrowed::decode_log_object(&log, true)
                                            .map_err(|e| format!("Failed to decode log object: {}", e))?;

                                        let intent_id = U256::from_dec_str(&event.intentId.to_string()).unwrap();

                                        let block_number_plain: u64 = number.as_u64();
                                        let intent = get_intent_info_by_block_number(client.clone(), intent_id, block_number_plain).await;
                                        let token_in_str = format!("{:?}", intent.token_in.clone());
                                        let token_in_price = crate::price_client::get_price(token_in_str).await.unwrap_or(None);
                                        let token_in_price = match token_in_price{
                                            Some(token_in_price) => {
                                                Some(token_in_price.price)
                                            }
                                            None => {
                                                None
                                            }
                                        };
                                        let token_out_price = crate::price_client::get_price(intent.token_out.to_string()).await.unwrap_or(None);
                                        let token_out_price = match token_out_price{
                                            Some(token_out_price) => {
                                                Some(token_out_price.price)
                                            }
                                            None => {
                                                None
                                            }
                                        };
                                        // let current_time = chrono::Utc::now().timestamp();
                                        //current time in sec
                                        let current_time = time::SystemTime::now()
                                            .duration_since(time::UNIX_EPOCH)
                                            .unwrap()
                                            .as_secs();
                                        let db_eth_intent = SolanaEthIntents {
                                            intent_id: intent_id.to_string(),
                                            is_cancelled: false,
                                            is_solved: false,
                                            user_in: format!("{:?}", intent.src_user),
                                            user_out: intent.dst_user.clone(),
                                            token_in: format!("{:?}", intent.token_in),
                                            price_token_in: token_in_price,
                                            amount_in: intent.amount_in.as_u64() as i64,
                                            token_out: intent.token_out.clone(),
                                            price_token_out: token_out_price,
                                            amount_out: intent.amount_out.as_u64() as i64,
                                            winner_solver: intent.winner_solver.clone(),
                                            creation_timestamp_in_sec: current_time as i64,
                                            timeout_timestamp_in_sec: intent.timeout.as_u64() as i64,
                                            cancelled_timestamp_in_sec: None,
                                            solved_timestamp_in_sec: None,
                                            single_domain: false,
                                            solver_transfer_data_winner_solver: None,
                                            solver_transfer_data_token: None,
                                            solver_transfer_data_user: None,
                                            solver_transfer_data_amount: None,
                                            transaction_hash: format!("{:?}", tx_hash),
                                            chain_id: 0, //0 for ethereum, 1 for solana
                                        };
                                        log::warn!("Storing funds escrowed event");
                                        store_eth_event(db_eth_intent, connection);
                                        continue;
                                    }
                                }

                                // let funds_escrowed = fetch_event::<FundsEscrowed>(&topic, data.clone(), FUNDS_ESCROWED)?;
                                // if let Some(funds_escrowed) = funds_escrowed{
                                //     let intent_id = U256::from_dec_str(&funds_escrowed.intentId.to_string()).unwrap();
                                //     let intent = get_intent_info(client.clone(), intent_id).await;
                                //     let token_in_price = crate::price_client::get_price(intent.token_in.to_string()).await.unwrap_or(None);
                                //     let token_in_price = match token_in_price{
                                //         Some(token_in_price) => {
                                //             Some(token_in_price.price)
                                //         }
                                //         None => {
                                //             None
                                //         }
                                //     };
                                //     let token_out_price = crate::price_client::get_price(intent.token_out.to_string()).await.unwrap_or(None);
                                //     let token_out_price = match token_out_price{
                                //         Some(token_out_price) => {
                                //             Some(token_out_price.price)
                                //         }
                                //         None => {
                                //             None
                                //         }
                                //     };
                                //     let db_eth_intent = SolanaEthIntents {
                                //         intent_id: funds_escrowed.intentId.to_string(),
                                //         is_cancelled: false,
                                //         is_solved: false,
                                //         user_in: intent.src_user.clone().to_string(),
                                //         user_out: intent.dst_user.clone(),
                                //         token_in: intent.token_in.clone().to_string(),
                                //         price_token_in: token_in_price,
                                //         amount_in: intent.amount_in.as_u64() as i64,
                                //         token_out: intent.token_out.clone(),
                                //         price_token_out: token_out_price,
                                //         amount_out: intent.amount_out.as_u64() as i64,
                                //         winner_solver: intent.dst_user,
                                //         creation_timestamp_in_sec: 0,
                                //         timeout_timestamp_in_sec: intent.timeout.as_u64() as i64,
                                //         cancelled_timestamp_in_sec: None,
                                //         solved_timestamp_in_sec: None,
                                //         single_domain: false,
                                //         solver_transfer_data_winner_solver: None,
                                //         solver_transfer_data_token: None,
                                //         solver_transfer_data_user: None,
                                //         solver_transfer_data_amount: None,
                                //         transaction_hash: tx_hash.to_string(),
                                //         chain_id: 0, //0 for ethereum, 1 for solana
                                //     };
                                //     store_eth_event(db_eth_intent, connection);
                                //     continue;
                                // }

                                let cross_chain_msg_solver = fetch_event::<CrossChainMsgSolver>(&topic, data.clone(), "b79edb1ec94e22231f70dbcaea4d2a07653a451ed3acd092a3a52f728466538e", "0xb79edb1ec94e22231f70dbcaea4d2a07653a451ed3acd092a3a52f728466538e")?;
                                if let Some(cross_chain_msg_solver) = cross_chain_msg_solver {
                                    let intent_id = cross_chain_msg_solver.intentId;
                                    log::warn!(
                                        "Storing cross chain msg solver event : {:?}",
                                        intent_id
                                    );
                                    //store into db
                                    let amount = U256::from_dec_str(
                                        &cross_chain_msg_solver.amount.to_string(),
                                    )
                                    .unwrap();
                                    let amount = amount.as_u64();
                                    //to u64
                                    store_eth_event_cross_chain_msg_solver(
                                        intent_id.clone(),
                                        cross_chain_msg_solver.winnerSolver,
                                        cross_chain_msg_solver.token,
                                        cross_chain_msg_solver.user.to_string(),
                                        amount as i64,
                                        connection,
                                    );
                                    log::warn!(
                                        "Stored cross chain msg solver event : {:?}",
                                        intent_id
                                    );
                                    continue;
                                }

                                // let cross_chain_msg_user = fetch_event::<CrossChainMsgUser>(&topic, data.clone(), CROSS_CHAIN_MSG_USER)?;
                                // if let Some(cross_chain_msg_user) = cross_chain_msg_user{
                                //     store_eth_event_cross_chain_msg_user(
                                //         cross_chain_msg_user.intentId.to_string(),
                                //         connection
                                //     );
                                //     continue;
                                // }

                                let update_intent = fetch_event::<UpdateIntent>(&topic, data.clone(), "69c400fdb055bc268056963cf3efc35481c65b0e50e39407d150445360cae82d", "0x69c400fdb055bc268056963cf3efc35481c65b0e50e39407d150445360cae82d")?;
                                if let Some(update_intent) = update_intent {
                                    let intent_id =
                                        U256::from_dec_str(&update_intent.intentId.to_string())
                                            .unwrap();
                                    let intent = get_intent_info(client.clone(), intent_id).await;
                                    update_eth_event(
                                        update_intent.intentId.to_string(),
                                        format!("{:?}", intent.src_user.clone()),
                                        intent.dst_user.clone(),
                                        format!("{:?}", intent.token_in.clone()),
                                        intent.amount_in.as_u64() as i64,
                                        intent.token_out.clone(),
                                        intent.amount_out.as_u64() as i64,
                                        intent.winner_solver,
                                        connection,
                                    );
                                    continue;
                                }

                                let send_funds_to_user_event = fetch_event::<SendFundsToUserEvent>(&topic, data.clone(), "fd13724b7777811248500abdeb67b68ca991ee30231bab21126eb5eba390a93c", "0xfd13724b7777811248500abdeb67b68ca991ee30231bab21126eb5eba390a93c")?;
                                if let Some(send_funds_to_user_event) = send_funds_to_user_event {
                                    update_eth_event_send_funds_to_user_event(
                                        send_funds_to_user_event.intent_id.to_string(),
                                        send_funds_to_user_event.winnerSolver.clone().to_string(),
                                        connection,
                                    );
                                    continue;
                                }

                                // let on_receive_transfer_user = fetch_event::<OnReceiveTransferUser>(&topic, data.clone(), ON_RECEIVE_TRANSFER_USER)?;
                                // if let Some(on_receive_transfer_user) = on_receive_transfer_user{
                                //     //skip
                                //     continue;
                                // }

                                // let on_receive_transfer_solver = fetch_event::<OnReceiveTransferSolver>(&topic, data.clone(), ON_RECEIVE_TRANSFER_SOLVER)?;
                                // if let Some(on_receive_transfer_solver) = on_receive_transfer_solver{
                                //     //skip
                                //     continue;
                                // }
                            }
                        }
                    }
                    Err(err) => {
                        error!("Error fetching logs: {:?}", err);
                        return Err(format!("Error fetching logs: {}", err));
                    }
                }
            }
        }

        Ok(())
    }

    async fn get_intent_info(client: Arc<Provider<Http>>, intent_id: U256) -> IntentInfo {
        let contract_address = ESCROW_SC_ETHEREUM.parse::<Address>().unwrap();
        let contract = Escrow::new(contract_address, client.clone());

        let (
            token_in,
            amount_in,
            src_user,
            token_out,
            amount_out,
            dst_user,
            winner_solver,
            timeout,
        ) = contract
            .get_intent_info(intent_id.into())
            .call()
            .await
            .unwrap();

        IntentInfo {
            token_in,
            amount_in,
            src_user,
            token_out,
            amount_out,
            dst_user,
            winner_solver,
            timeout,
        }
    }

    async fn get_intent_info_by_block_number(
        client: Arc<Provider<Http>>,
        intent_id: U256,
        block: u64,
    ) -> IntentInfo {
        let contract_address = ESCROW_SC_ETHEREUM.parse::<Address>().unwrap();
        let contract = Escrow::new(contract_address, client.clone());

        let block_number = BlockNumber::Number(block.into());
        let (
            token_in,
            amount_in,
            src_user,
            token_out,
            amount_out,
            dst_user,
            winner_solver,
            timeout,
        ) = contract
            .get_intent_info(intent_id.into())
            .block(block_number)
            .call()
            .await
            .unwrap();

        if amount_in.as_u64() == 0 {
            let block_number = BlockNumber::Number((block + 1).into());
            let (
                token_in,
                amount_in,
                src_user,
                token_out,
                amount_out,
                dst_user,
                winner_solver,
                timeout,
            ) = contract
                .get_intent_info(intent_id.into())
                .block(block_number)
                .call()
                .await
                .unwrap();
            return IntentInfo {
                token_in,
                amount_in,
                src_user,
                token_out,
                amount_out,
                dst_user,
                winner_solver,
                timeout,
            };
        }

        IntentInfo {
            token_in,
            amount_in,
            src_user,
            token_out,
            amount_out,
            dst_user,
            winner_solver,
            timeout,
        }
    }
}
