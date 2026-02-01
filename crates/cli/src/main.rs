use anyhow::Result;
use clap::{Parser, Subcommand};
use sellect_core::{IpcRequest, IpcResponse, LookupRequest, SOCKET_PATH};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::UnixStream,
};

#[derive(Parser)]
struct Args {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    Ping,
    Lookup {
        #[arg(long)]
        text: String,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    match args.cmd {
        Cmd::Ping => {
            let resp = send(IpcRequest::Ping).await?;
            print_response(resp);
        }
        Cmd::Lookup { text } => {
            let resp = send(IpcRequest::Lookup(LookupRequest { text })).await?;
            print_response(resp);
        }
    }

    Ok(())
}

async fn send(req: IpcRequest) -> Result<IpcResponse> {
    let mut stream = UnixStream::connect(SOCKET_PATH).await?;

    let msg = serde_json::to_vec(&req)?;
    stream.write_all(&msg).await?;

    stream.shutdown().await?;

    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).await?;

    let resp: IpcResponse = serde_json::from_slice(&buf)?;
    Ok(resp)
}

fn print_response(resp: IpcResponse) {
    match resp {
        IpcResponse::Pong => println!("pong! daemon alive"),

        IpcResponse::LookupResult(r) => {
            println!("original: {}", r.original);
            println!("pt: {}", r.translation_pt);
            if let Some(def) = r.definition_en {
                println!("\nen:\n{def}");
            }
        }

        IpcResponse::Error(e) => {
            eprintln!("error: {e}");
        }
    }
}
