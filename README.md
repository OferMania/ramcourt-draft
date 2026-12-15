# RamCourt

A Rust-based, strongly-consistent, fault-tolerant distributed key-value
store, inspired by RAMCloud. RamCourt's defining property: every update,
delete, and table clear requires clients to supply the correct current
version (or table_version, for whole-table operations) before a mutation
is permitted — a mandatory version-verification model, not an optional
client-side check. This prevents accidental updates based on stale
assumptions about the data's current state.

RamCourt is currently a single-node, in-memory key-value store, but not forever. See
[Known Limitations](#known-limitations) for what's not built yet.

See [Documents](#documents) for related RamCourt articles.

## Alternate Introduction to RamCourt

- RamCourt is a kv-storage system (aka in-memory database).

- It differs from other similar kv-storage solutions in that: correct assumptions are mandatory before a client is permitted to update a key. Contending clients must "know" what is going before updating.

- Inspired by work at Stateless on RAMCloud and nfapp to correctly update values with correct assumption, which was in turn inspired by an observation on "molecular interactions" by coworker Dan Noland.

-- In more detail, Dan proposed the idea, I was convinced, implemented it on his behalf, then introduced tests to make sure it works for the scenarios relevant to customers!

- RamCourt resembles this work, but takes some different approaches:
-- version check behaviors are on the servers, not the client application
-- client-visible versions are UUID's

## Getting Started with Local Testing

Run `cargo build` to build the code.
Run `cargo run` to bring up the server on localhost.

From a different terminal window, you can interact with localhost:

Healthcheck the server:

```
curl -i -X GET http://localhost:8080/health
```

Create a table "abcd" with a key "efgh", and set it's value "Hello World":

```
curl -i -X PUT http://localhost:8080/kv/abcd:efgh -H "Content-Type: application/json" -d '{"value": "Hello World", "duration_secs": 180}'
```

Get the value for table "abcd" and key "efgh":

```
curl -i -X GET http://localhost:8080/kv/abcd:efgh
```

Record the version returned here if you want to update this table and key — suppose it's `9bffaa74-fcf0-4020-a100-ff16ffab4003`.

The subsequent update REQUIRES you know the version of what you are changing. RamCourt requires clients to have the correct assumptions prior to updating.

Now let's change the value for the key using our version:

```
curl -i -X PUT http://localhost:8080/kv/abcd:efgh -H "Content-Type: application/json" -d '{"value": "Goodbye World", "duration_secs": 360, "version":"9bffaa74-fcf0-4020-a100-ff16ffab4003"}'
```

Record the version that comes from the output (note: do not get confused with table_version, which is a different field). Note that the version that is outputted will be different than what you passed as input. If you forget the version, you can always find it out from a GET like before:

```
curl -i -X GET http://localhost:8080/kv/abcd:efgh
```

Suppose you find out the updated version is `264f4578-d401-4acd-865f-31dae9f222d4`.

To delete key "efgh" in table "abcd", you need to know that version:

```
curl -i -X DELETE http://localhost:8080/kv/abcd:efgh -H "Content-Type: application/json" -d '{"version":"264f4578-d401-4acd-865f-31dae9f222d4"}'
```

Anytime you perform GETs, PUTs, or DELETEs, you get back a response with `table_version`. That's different from `version` — `version` is specific to a single key-value entry, `table_version` is the version for the whole table.

If you forget the `table_version` for table "abcd", here's a simple way to find it:

```
curl -i -X GET http://localhost:8080/kv/abcd
```

Suppose `table_version` is `ff17b1fc-3e1b-4fec-83d9-22f30ad18efa`.

To drop table "abcd" you can do:

```
curl -i -X DELETE http://localhost:8080/kv/abcd -H "Content-Type: application/json" -d '{"table_version":"ff17b1fc-3e1b-4fec-83d9-22f30ad18efa"}'
```

## Other Things to Try in Local Testing
You can find them here. In this doc, `server$` refers to your local ramcourt server, `client-1$` and `client-2$` refers to contending clients using ramcourt.

- [Demo](./docs/demo.md)

## Testing

To quickly setup clstr-rc, which is clstr adapted for RamCourt's version verification, then run this command:

```
chmod +x setup_clstr_rc.sh
./setup_clstr_rc.sh
```

Note that `main` branch of clstr-rc is used by default. To instead use a different branch in clstr-rc, you can do:

```
chmod +x setup_clstr_rc.sh
CLSTR_BRANCH='some-branch' ./setup_clstr_rc.sh
```

After setup_clstr_rc.sh is ran, there should be a clstr tool present. But first, let's make sure RamCourt is built:

```
cargo build
```

To run RamCourt against clstr tests, you can do:

```
./clstr test
```

Please note that RamCourt works against the first three set of tests in clstr at the moment (http_api, persistence, crash-recovery), but doing `./clstr next` beyond the last of these will advance clstr internal-state to a set of tests that do not yet work for RamCourt.

To restart clstr, simply change the "stage" field in clstr.yaml over to "http_api", then rerun `./clstr test`

RamCourt's HTTP API is tested using clstr-rc, a fork of [clstr](https://github.com/clstr-io/clstr), adapted for RamCourt's version-verification response format: [clstr-rc](https://github.com/OferMania/clstr-rc). See that repo for build/setup instructions.

## Known Limitations

- Multi-table support is ready, and entire node persists (it survives crashes), but no support for persist-interruption during mid-persistence yet.
- Single node only; no backup propagation or replication between nodes yet.
- Recovery; if a node goes down, no attempt is made to recover its data from other nodes and make a different node primary owner for that data.
- Singular global lock for everything. We want to eventually permit work on different tables in RamCourt at the same time, and eventually keys/attributes where simultaneous access is permissable.

## Current Architecture Summary
- Multinode cluster
- Multi-table support
- Persistence on single-node without data sharing (Crash Durability)
- Single global RwLock (similar to Mutex) on ALL tables

## Minimum Viable Product Goal
Trying to stay Realistic yet Ambitious.

This is the "minimum" achievement list necessary to convert "ramcourt-draft" into "ramcourt"

- Single node design that scales to multiple nodes
- Backup-Designation with Write acknowledged
- Crash Recovery of Judge Servers WITH data-sharing verified

Steps to reach MVP:
  1. message-passing workers in one process, tests still pass
  2. backups and acks
  3. kill-a-master test

Test driven architecture decisions:
- message q's btw workers
- tape segments per table that are either append only or immutable after being locked
- ingress, egress, coordinator, and n judge workers
- workers:
    - coordinator assigns tables to judges & notifies ingress worker
    - ingress worker accepts requests & assigns correct judge to work on request
    - judges designate backups, clean their own tables, process requests from ingress worker, notifies egress worker of results
    - egress worker reports results back to clients

## Reach Goals Beyond MVP
- Subscription updates for keys
- Fixed table schemas and attribute-versions
- Coordination Election & Consensus
- Log Representation
- Log Compaction
- Log Cleanup

## Open Questions
- name something that bit you moving from one node to many?
- will attribute versions under key versions be helpful?
- should requests be interrupted while table-cleaning is ongoing?
- reading group for kv-storage?

## Inspiration & Tooling

The HTTP API and in-memory store stages were built following the stages
outlined in [clstr.io's key-value store challenge](https://clstr.io/kv-store/),
with reference to [this blog post on building an in-memory KV store](https://stephenmwangi.com/blog/in-memory-key-value-store/).
Implementation is independent, in Rust rather than the challenge's
reference Go implementation. Where the challenge's spec was silent,
notable original design choices include:

- Mandatory version-verification on every update, delete, and table
  clear — not part of the base challenge, and the defining property
  of RamCourt.
- `table_version`, naming chosen ahead of planned multi-table support
  (see Known Limitations).
- `expiration`, there are tests surrounding expiration of keys in tables,
  as well as renewing a key while value doesn't change

Test tooling: [clstr-rc](https://github.com/OferMania/clstr-rc), a fork
of clstr adapted to verify RamCourt's version-verification response
format, including a 100-concurrent-write test confirming exactly one
writer succeeds under contention.

## Expiration and Writes
RamCourt has a duration_secs field, which controls how long a key lives. A
value of 0 means the key never expires. Any other value expires the key that
many seconds after the write. If duration_secs is omitted, it is assumed to be
unchanged in the event the key already exists, or default to 300 seconds for an
nonexistent key. Each write sets the lifetime from scratch, so omitting
duration_secs on an update renews the key for that duration amount of time from
now, ie previous duration_secs is assumed.

Similarly, omitting a value when writing a key is assumed to "preserve" exiting
value. It will merely renew the key.

Expired keys are treated as absent immediately: reads return 404, and a new key
can be created without supplying the old version. A background task frees the
memory about once per second, but nothing depends on that timing

UUID for table does not change when a key expires. UUID for a value and table
do not change if a client is simply "refreshing" a key without changing value.
However, if an update changes the value then UUID for the key and table will
change. If an update change the key from nonexpiring to expiring, or vice
versa, the UUID's for key and table will also change. If an update removes an
unexpired key, then table UUID will change.

Value field must exist and be nonempty on creating a key. On an update, when
value field is empty or omitted, we assume to be renewing the key with current
value unchanged.

## Documents

Here is a current list of Discussion Documents for RamCourt:

- [Design Notes](./docs/design-notes.md)
- [Why UUID for Versions](./docs/why-uuid-versions.md)
- [RamCourt Basic Persistence](./docs/ramcourt-basic-persistence.md)

## License

[Apache 2.0](./LICENSE). See [CONTRIBUTING.md](./CONTRIBUTING.md) and
[CODE_OF_CONDUCT.md](./CODE_OF_CONDUCT.md) for contribution guidelines.

