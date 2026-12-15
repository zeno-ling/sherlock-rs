# sherlock-rs

sherlock 的 Rust 重写版。输入用户名，并发探测 400+ 社交网站，输出哪些站点存在同名账号。

## 为什么重写

| 维度 | Python sherlock | sherlock-rs |
|------|----------------|-------------|
| 并发模型 | 线程池 + requests，受 GIL 限制 | tokio 异步，单线程驱动 |
| 依赖 | pandas、requests、colorama 等，pip 装完 ~100MB | 静态二进制约 5MB，零运行时依赖 |
| 启动 | 导入 pandas 等，冷启动 1s+ | <10ms |
| 分发 | pip/pipx，需要 Python 环境 | 单文件，Alpine/路由器/CI 直接跑 |

## 使用

```bash
# 编译
cargo build --release

# 查询单个用户名（自动从 sherlock 官方仓库加载站点清单）
./target/release/sherlock-rs torvalds

# 只显示已找到的账号
./target/release/sherlock-rs torvalds --found-only

# 输出 JSON
./target/release/sherlock-rs torvalds --json

# 支持 {?} 符号展开，分别尝试 _ - . 三种分隔
./target/release/sherlock-rs "foo{?}bar"

# 自定义站点清单、并发数、超时
./target/release/sherlock-rs torvalds -s data.json -c 128 -t 15
```

## 兼容性

- 直接读取 sherlock 官方 `data.json`，格式完全兼容。
- Python 正则的 lookahead/lookbehind（`(?=...)`、`(?<!...)`）Rust `regex` crate 不支持；这类站点会标记为 `Unknown` 而不发请求，与原版「规则无法验证就跳过」的行为一致。
- `errorType: response_url` 的站点，重定向策略与原版有差异：原版禁止重定向后用状态码判断，本版统一允许最多 10 次重定向。对结果影响很小，但严格场景建议用 Python 版核对。

## 验证

以 `torvalds` 为输入，Rust 版命中 87/481 个站点，耗时 88 秒；主要延迟来自外部站点本身的响应速度。

## Star 增长曲线

![star history](assets/star-history.svg)

> 更新图表：`python3 scripts/star_history.py zeno-ling/sherlock-rs assets/star-history.svg`
