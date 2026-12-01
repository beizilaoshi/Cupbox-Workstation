#[tokio::main]
async fn main() {
    if let Err(error) = cupbox_workstation_lib::run_mcp_stdio().await {
        eprintln!("Cupbox MCP: {error}");
        std::process::exit(1);
    }
}
