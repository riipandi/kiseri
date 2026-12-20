---
title: Operations
description: "Handle what goes wrong or runs long in a running program with Kiseri: the Error type, cancelling a dropped query, and logging every query."
---

# Operations

What happens around a query once it runs: how a failure reaches you, what a dropped future does to the query behind it, and how to see every query that ran.

| Page | Read it when |
| --- | --- |
| [Errors](/guide/operations/errors) | You match on an `Error`, or tell a constraint failure from other database errors |
| [Cancellation](/guide/operations/cancellation) | A timeout or a `select!` drops a query in flight, and you choose what happens to it |
| [Logging queries](/guide/operations/logging) | You log each query's SQL, duration, row count, and outcome as a `tracing` event |
