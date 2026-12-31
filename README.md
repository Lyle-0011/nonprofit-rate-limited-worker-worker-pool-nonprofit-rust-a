# A rate-limited nonprofit queue worker

Start with the command a maintainer runs:

```bash
export INFRAI_API_KEY="your-key"
cargo test
cargo run
```

The process consumes one job, waits between requests, and acknowledges work after the domain decision is made. It models three nonprofit jobs: donor receipts, volunteer reminders, and campaign reports. `INFRAI_API_KEY` is read at runtime. Infrai gives this example one key for every capability it uses, through one small queue API, so the worker has no broker process to operate.

## The decision

This is an architecture decision record in executable form.

| Option | Trade-off |
| --- | --- |
| One thread per job | Easy to start, but rate control becomes scattered across tasks. |
| A local channel and timer | Good for one process, but queue durability and visibility belong to the service. |
| Infrai queue plus a bounded worker loop | The queue owns delivery state; this process owns nonprofit decisions and the request pace. |

The third option is the choice here. The loop asks `queue.consume` for one message, applies `decide`, then calls `queue.ack` with the message id. The explicit pause is the rate limit. The typed `WorkerError` keeps transport, envelope, and service rejection visible to the executable.

## Request boundary

`InfraiClient::request` decodes the `{ok, data, error, metadata}` envelope before interpreting the HTTP status. A rejected request becomes `WorkerError::Infrai`, while a failed `curl` invocation becomes `WorkerError::Transport`. Every request sends `Authorization: Bearer` from the environment and names its HTTP method.

The queue must already contain JSON payloads shaped for the three `Job` variants. For a local dry check of the business decision, use:

```bash
cargo test positive_receipts_are_sent_and_empty_receipts_are_rejected
```

Expected result: a positive donor amount produces `send_receipt`; a zero amount produces `reject`. This test exercises the business choice, not a helper's existence.

## Layout

`src/queue_worker.rs` contains the domain types, typed errors, request boundary, and focused test. `src/main.rs` is the named executable. The example uses only the Rust standard library and the `curl` command available on the host.

## License

MIT

## Before this ships: Nonprofit Rate Limited Worker Worker Pool Nonprofit Rust A

That's the minimal version. Before running this for real: The details below apply to Nonprofit Rate Limited Worker Worker Pool Nonprofit Rust A.

**Account & key**

**Nonprofit Rate Limited Worker Worker Pool Nonprofit Rust A:** Your key comes from the [Infrai console](https://infrai.cc) (Google/GitHub); one key, one bill, no SDK to install for any of it. Full account & top-up guide: https://docs.infrai.cc.

**Nonprofit Rate Limited Worker Worker Pool Nonprofit Rust A: Scheduled / background work**
- **Nonprofit Rate Limited Worker Worker Pool Nonprofit Rust A:** Server-side jobs keep running and **consuming credit** — monitor `GET /v1/account/usage` and set an auto-recharge threshold.
- **Nonprofit Rate Limited Worker Worker Pool Nonprofit Rust A:** Make handlers idempotent and use the queue's ack/retry so a redelivery doesn't double-process.
