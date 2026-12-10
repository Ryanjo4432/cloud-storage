use std::path::PathBuf;
use std::process;

use clap::{Parser, Subcommand};

use coldstore::config::Config;
use coldstore::store::Store;
use coldstore::types::Tier;
use coldstore::{lifecycle, Result};

#[derive(Parser)]
#[command(name = "coldstore", about = "cold/archival object storage gateway")]
struct Cli {
    /// path to the config file
    #[arg(short, long, default_value = "coldstore.toml")]
    config: PathBuf,

    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// store a local file under bucket/key
    Put {
        bucket: String,
        key: String,
        file: PathBuf,
    },
    /// fetch an object out to a local file
    Get {
        bucket: String,
        key: String,
        out: PathBuf,
    },
    /// list objects in a bucket
    Ls { bucket: Option<String> },
    /// show metadata for one object
    Stat { bucket: String, key: String },
    /// move an object to hot|cold|archive
    Tier {
        bucket: String,
        key: String,
        tier: String,
    },
    /// pull an archived object back to cold for a while
    Restore {
        bucket: String,
        key: String,
        #[arg(short, long, default_value_t = 7)]
        days: i64,
    },
    /// delete an object
    Rm { bucket: String, key: String },
    /// apply the lifecycle rules
    Lifecycle {
        #[command(subcommand)]
        action: LifecycleCmd,
    },
}

#[derive(Subcommand)]
enum LifecycleCmd {
    Run,
}

fn main() {
    let cli = Cli::parse();
    if let Err(e) = run(cli) {
        eprintln!("error: {e}");
        process::exit(1);
    }
}

fn run(cli: Cli) -> Result<()> {
    let cfg = Config::load(&cli.config)?;
    let mut store = Store::open(&cfg.data_root)?;

    match cli.cmd {
        Cmd::Put { bucket, key, file } => {
            let m = store.put(&bucket, &key, &file)?;
            println!("put {}/{}  {} bytes  {}", m.bucket, m.key, m.size, &m.sha256[..12]);
        }
        Cmd::Get { bucket, key, out } => {
            store.get(&bucket, &key, &out)?;
            println!("wrote {}", out.display());
        }
        Cmd::Ls { bucket } => match bucket {
            Some(b) => list_bucket(&store, &b),
            None => {
                for b in store.buckets() {
                    println!("{b}");
                }
            }
        },
        Cmd::Stat { bucket, key } => {
            let m = store.stat(&bucket, &key)?;
            println!("key      {}", m.key);
            println!("bucket   {}", m.bucket);
            println!("size     {}", m.size);
            println!("sha256   {}", m.sha256);
            println!("tier     {}", m.tier);
            println!("created  {}", m.created);
            println!("modified {}", m.modified);
            if let Some(until) = m.restore_until {
                println!("restored until {until}");
            }
        }
        Cmd::Tier { bucket, key, tier } => {
            let t: Tier = tier.parse()?;
            store.set_tier(&bucket, &key, t)?;
            println!("{bucket}/{key} -> {t}");
        }
        Cmd::Restore { bucket, key, days } => {
            store.restore(&bucket, &key, days)?;
            println!("restoring {bucket}/{key} for {days}d");
        }
        Cmd::Rm { bucket, key } => {
            store.delete(&bucket, &key)?;
            println!("removed {bucket}/{key}");
        }
        Cmd::Lifecycle { action } => match action {
            LifecycleCmd::Run => {
                let moves = lifecycle::run(&mut store, &cfg)?;
                if moves.is_empty() {
                    println!("nothing to do");
                }
                for m in moves {
                    println!("{}/{}  {} -> {}", m.bucket, m.key, m.from, m.to);
                }
            }
        },
    }
    Ok(())
}

fn list_bucket(store: &Store, bucket: &str) {
    for m in store.list(bucket) {
        println!("{:<8} {:>10}  {}", m.tier.to_string(), m.size, m.key);
    }
}
