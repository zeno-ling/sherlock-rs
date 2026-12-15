use anyhow::Result;
use clap::Parser;
use futures::stream::{self, StreamExt};
use sherlock_rs::probe::{probe_site, QueryStatus};
use sherlock_rs::site::SiteData;
use std::time::Instant;

#[derive(Parser)]
#[command(name = "sherlock-rs", version, about = "Find usernames across social networks (Rust rewrite of sherlock)")]
struct Args {
    /// 要查询的用户名，支持 {?} 符号展开（_ - .）
    usernames: Vec<String>,
    /// 站点清单 JSON 路径，默认从 sherlock 官方仓库加载
    #[arg(short, long)]
    site_data: Option<String>,
    /// 并发请求数
    #[arg(short, long, default_value_t = 64)]
    concurrency: usize,
    /// 单站点超时（秒）
    #[arg(short, long, default_value_t = 30)]
    timeout: u64,
    /// 输出 JSON 结果
    #[arg(long)]
    json: bool,
    /// 只显示已找到的账号
    #[arg(long)]
    found_only: bool,
}

const SITE_DATA_URL: &str = "https://v6.gh-proxy.org/https://raw.githubusercontent.com/sherlock-project/sherlock/master/sherlock_project/resources/data.json";

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    let raw = if let Some(path) = &args.site_data {
        std::fs::read_to_string(path)?
    } else {
        let client = reqwest::Client::new();
        client.get(SITE_DATA_URL).send().await?.error_for_status()?.text().await?
    };

    // data.json 顶层有 $schema 字段，先剥离
    let mut v: serde_json::Value = serde_json::from_str(&raw)?;
    if let Some(obj) = v.as_object_mut() {
        obj.remove("$schema");
    }
    let site_data: SiteData = serde_json::from_value(v)?;
    eprintln!("加载 {} 个站点", site_data.len());

    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::limited(10))
        .build()?;

    let start = Instant::now();
    for username in &args.usernames {
        let expanded = expand_username(username);
        for name in &expanded {
            let t0 = Instant::now();
            let results: Vec<_> = stream::iter(site_data.iter())
                .map(|(site, entry)| {
                    let client = &client;
                    let entry = entry.clone();
                    let name = name.clone();
                    let site = site.clone();
                    async move { probe_site(client, &site, &entry, &name, args.timeout).await }
                })
                .buffer_unordered(args.concurrency)
                .collect()
                .await;

            let elapsed = t0.elapsed();
            let mut found = 0;
            let mut total = 0;
            for r in results {
                let r = match r {
                    Ok(r) => r,
                    Err(e) => {
                        eprintln!("[error] {}", e);
                        continue;
                    }
                };
                total += 1;
                if r.status == QueryStatus::Claimed {
                    found += 1;
                }
                if args.found_only && r.status != QueryStatus::Claimed {
                    continue;
                }
                if args.json {
                    println!("{}", serde_json::json!({
                        "site": r.site,
                        "url": r.url_user,
                        "status": format!("{:?}", r.status).to_lowercase(),
                        "http_status": r.http_status,
                        "elapsed_ms": r.elapsed_ms,
                    }));
                } else {
                    let tag = match r.status {
                        QueryStatus::Claimed => "✔",
                        QueryStatus::Available => "✖",
                        QueryStatus::Illegal => "⊘",
                        QueryStatus::Waf => "⚠",
                        QueryStatus::Unknown => "?",
                    };
                    println!("[{}] {:30} {}", tag, r.site, r.url_user);
                }
            }
            eprintln!(
                "{}: 找到 {}/{} 个站点，耗时 {:.1}s",
                name,
                found,
                total,
                elapsed.as_secs_f64()
            );
        }
    }
    eprintln!("总耗时 {:.1}s", start.elapsed().as_secs_f64());
    Ok(())
}

fn expand_username(username: &str) -> Vec<String> {
    if !username.contains("{?}") {
        return vec![username.to_string()];
    }
    let mut out = vec![];
    for sym in ["_", "-", "."] {
        out.push(username.replace("{?}", sym));
    }
    out
}
