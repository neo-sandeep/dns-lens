# 14 — Performance and Resource Budget

## 1. Goal

DNS Lens should feel like a small desktop utility, not a continuously busy monitoring suite.

Do not promise specific RAM/CPU numbers before measuring a representative build. Establish baselines early and record machine, OS, dataset size and test method.

## 2. Performance requirements

- Low idle CPU.
- Bounded memory usage.
- Fast cold start.
- Responsive history search.
- Efficient large-history rendering.
- Batched database writes.
- Bounded event queues.
- No unnecessary network calls.
- No full-table transfer to frontend.
- No unbounded logs or database growth.

## 3. Measurement plan

Measure:
- cold startup time;
- idle CPU after startup;
- idle and active memory;
- CPU under event bursts;
- database size growth;
- ingestion throughput;
- query latency for common filters;
- chart aggregation latency;
- UI responsiveness with large histories.

Use repeatable tests and record the test machine.

## 4. Implementation practices

- Use indexes based on measured query plans.
- Paginate or virtualize history.
- Batch writes and UI events.
- Debounce search.
- Cache only where invalidation is correct.
- Use bounded channels/queues.
- Prune history in batches.
- Avoid polling when event notifications are available.

## 5. Performance regression

Record baseline metrics and compare after significant changes. Investigate regressions rather than hiding them by weakening tests.
