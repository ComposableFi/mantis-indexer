mod chains;

use crate::solana::solana_chain::solana_listening;
use actix_web::{web, App, HttpResponse, HttpServer, Responder};
use ethereum::ethereum_chain::ethereum_listening;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_swagger_ui::SwaggerUi;
use std::env;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::broadcast;
use utoipa::{
    openapi::security::{ApiKey, ApiKeyValue, SecurityScheme},
    Modify, OpenApi,
};

mod schema;
mod models;
mod utils;

use crate::chains::*;
#[cfg(test)]
mod tests;

#[derive(Serialize, Deserialize, Clone, Debug, ToSchema)]
pub struct IntentResp{

}


#[utoipa::path(get, path = "/api/domain/getintents/{limit}", params(
    ("limit", description = "123456")
),
responses((status = 200, description = "{ 'status' : 'ok', 'data' : 'Intent object', 'message': '' }", body = IntentResp)))]
pub async fn get_intents(limit: web::Path<u32>) -> impl Responder {
    let connection = &mut crate::utils::establish_connection();
    let x = IntentResp {};
    HttpResponse::Ok().body(serde_json::to_string(&x).unwrap())
}

#[tokio::main]
// #[actix_web::main]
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

    // let tx_clone = Arc::clone(&tx);
    // let handle1 = tokio::spawn(async {
    //     match solana_listening(tx_clone).await {
    //         Ok(_) => println!("Solana listening finished"),
    //         Err(e) => panic!("Solana listening failed with error: {}", e),
    //     }
    // });

    if let Err(e) = handle0.await {
        panic!("Ethereum Task panicked: {:?}", e);
    }
    // if let Err(e) = handle1.await {
    //     panic!("Solana Task panicked: {:?}", e);
    // }
}

// #[tokio::main]
// #[actix_web::main]
async fn main2() -> std::io::Result<()> {
    dotenv::dotenv().ok();
    init_system().await;

    // let (tx, _rx) = broadcast::channel(50);
    // let tx = Arc::new(tx);

    // let tx_clone = Arc::clone(&tx);
    // let handle0 = tokio::spawn(async {
    //     match ethereum_listening("solana", tx_clone).await {
    //         Ok(_) => println!("Ethereum listening finished"),
    //         Err(e) => panic!("Ethereum listening failed with error: {}", e),
    //     }
    // });

    // let tx_clone = Arc::clone(&tx);
    // let handle1 = tokio::spawn(async {
    //     match solana_listening(tx_clone).await {
    //         Ok(_) => println!("Solana listening finished"),
    //         Err(e) => panic!("Solana listening failed with error: {}", e),
    //     }
    // });

    

    #[derive(OpenApi)]
    #[openapi(
        paths(
            get_intents,
        ),
        components(
            schemas(IntentResp),
        ),
        tags(
            (name = "todo", description = "Todo management endpoints.")
        )
    )]
    struct ApiDoc;

    let openapi = ApiDoc::openapi();
    HttpServer::new(move || {
        App::new()
            .service(web::resource("/api/domain/getintents/{limit}").route(web::get().to(get_intents)))
            .service(
                SwaggerUi::new("/swagger-ui/{_:.*}").url("/api-docs/openapi.json", openapi.clone()),
            )
    })
    .bind(("127.0.0.1", 8080))?
    .run()
    .await

    // if let Err(e) = handle0.await {
    //     panic!("Ethereum Task panicked: {:?}", e);
    // }
    // if let Err(e) = handle1.await {
    //     panic!("Solana Task panicked: {:?}", e);
    // }
}
