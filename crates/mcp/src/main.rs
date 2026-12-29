use rmcp::{ServiceExt, transport::stdio};
use sany_mcp::Sany;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    Sany::new().serve(stdio()).await?.waiting().await?;
    Ok(())
}
