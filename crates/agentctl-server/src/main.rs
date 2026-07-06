use agentctl_core::AgentCtlService;
use clap::Parser;

#[derive(Parser)]
#[command(name = "agentctl-server")]
struct Args {
    #[arg(long, default_value = "3000")]
    port: u16,
    #[arg(long, env = "AGENTCTL_DATA")]
    data: Option<String>,
    #[arg(long)]
    web_dir: Option<std::path::PathBuf>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let args = Args::parse();
    let svc = match args.data {
        Some(p) => AgentCtlService::open(p)?,
        None => AgentCtlService::open_default()?,
    };
    agentctl_server::run_server(svc, args.port, args.web_dir).await
}
