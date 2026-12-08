use actix_probe::start;

#[tokio::main]
async fn main() {
    let server = start().await.expect("start actix probe");
    tokio::signal::ctrl_c()
        .await
        .expect("listen for Ctrl+C");
    println!("shutting down");
    server.shutdown().await;
}
