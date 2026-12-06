RamCourt The Master Plan

# Introduction

## What is RamCourt?

- RamCourt is a kv-storage system (aka in-memory database).

- It differs from other similar kv-storage solutions in that: correct assumptions are mandatory before a client is permitted to update a key. Contending clients must "know" what is going before updating.

- Inspired by work at Stateless on RAMCloud and nfapp to correctly update values with correct assumption, which was in turn inspired by an observation on "molecular interactions" by coworker Dan Noland.

-- In more detail, Dan proposed the idea, I was convinced, implemented it on his behalf, then introduced tests to make sure it works for the scenarios relevant to customers!

- RamCourt resembles this work, but takes some different approaches:
-- version check behaviors are on the servers, not the client application
-- client-visible versions are UUID's

## Applications of RamCourt

- When Must Assumptions Be Correct? Here's some examples:
-- distributed server routing packets with shared state
-- multiplayer fighter/shooter game
-- financial system performing trades
-- blockchain updates

## Things I will need help on

- Accessibility: I want anyone to be able to use and mess around with RamCourt. (Integration of RamCourt to the Heap or other known appropriate Cloud Product???)

- Testing: Many things must work, but the one I care about the most? Try to Break Data Recovery for RamCourt, so it can be built better.

- MVP (Minimum Viable Product): After seeing "master plan" for RamCourt (in later slides), what are the riskiest parts that should get cut?

- Ingestion: How can the known applications of RamCourt (from earlier slide) be best converted into actionable RamCourt kv data? (This is not Cymbal, a database/programming-langauge that forces users to do things the "Cymbal way". RamCourt must be able to "work for you".)


## Hats Recap Summary (from last week)

- How do you build tests? And how did I build tests to verify correctness of Dan's idea for customers?

- You Balance TDD against TLD
-- Ie, balance Kent Beck against Jack Sparrow
- Final takeaways of this "balance":
-- Test first for rules you can state precisely
-- Test after for things you're still discovering
-- Always keep at least one black-box test 

# Demo

I shown off RamCort before, but in case you missed it, let me show it off again...

When client-2 FAILS to update, he sees the correct ACTUAL value and the correct EXPECTED version to use, this is intentional. He keeps trying until he succeeds!

client-1$ curl -i -X PUT http://localhost:8080/kv/abcd:efgh -H "Content-Type: application/json" -d '{"value": "Hello World" }'
HTTP/1.1 200 OK
content-type: application/json
content-length: 204
date: Sun, 06 Dec 2026 00:01:32 GMT

{"table":"abcd","key":"efgh","value":"Hello World","duration_secs":300,"expiration_secs":1796515592,"version":"f57962a8-6fc0-4206-9d00-ce5992d7fb1a","table_version":"4e39e5d4-c319-4a17-949c-07e3a133ab93"}

client-2$ curl -i -X PUT http://localhost:8080/kv/abcd:efgh -H "Content-Type: application/json" -d '{"value": "Final Countdown" }'
HTTP/1.1 400 Bad Request
content-type: application/json
content-length: 157
date: Sun, 06 Dec 2026 00:01:50 GMT

"version mismatch for table 'abcd', key 'efgh', value 'Hello World': expected f57962a8-6fc0-4206-9d00-ce5992d7fb1a, got 00000000-0000-0000-0000-000000000000"

client-1$ curl -i -X PUT http://localhost:8080/kv/abcd:efgh -H "Content-Type: application/json" -d '{"value": "Goodbye World", "version":"f57962a8-6fc0-4206-9d00-ce5992d7fb1a" }'
HTTP/1.1 200 OK
content-type: application/json
content-length: 206
date: Sun, 06 Dec 2026 00:02:28 GMT

{"table":"abcd","key":"efgh","value":"Goodbye World","duration_secs":300,"expiration_secs":1796515648,"version":"66ca54b6-67be-4030-83cd-4c26e23574ca","table_version":"1b42d8d3-664b-4dfe-8d2c-285888198534"}

client-2$ curl -i -X PUT http://localhost:8080/kv/abcd:efgh -H "Content-Type: application/json" -d '{"value": "Final Countdown", "version":"f57962a8-6fc0-4206-9d00-ce5992d7fb1a" }'
HTTP/1.1 409 Conflict
content-type: application/json
content-length: 159
date: Sun, 06 Dec 2026 00:02:48 GMT

"version mismatch for table 'abcd', key 'efgh', value 'Goodbye World': expected 66ca54b6-67be-4030-83cd-4c26e23574ca, got f57962a8-6fc0-4206-9d00-ce5992d7fb1a"

client-2$ curl -i -X PUT http://localhost:8080/kv/abcd:efgh -H "Content-Type: application/json" -d '{"value": "Final Countdown", "version":"66ca54b6-67be-4030-83cd-4c26e23574ca" }'
HTTP/1.1 200 OK
content-type: application/json
content-length: 208
date: Sun, 06 Dec 2026 00:03:12 GMT

{"table":"abcd","key":"efgh","value":"Final Countdown","duration_secs":300,"expiration_secs":1796515692,"version":"dcfbd756-7772-4a20-af05-5bae53ad701e","table_version":"de89a7c6-ec98-4ba6-b23c-24602e79cd12"}

# RamCourt Master Plan

## Black-box tests I'm keeping...

- I'm changing RamCourt's architecture very soon, but here are the Black-Box Tests that Must Pass No Matter What I Change (or Kick Over)...

- API behavior
-- Especially Concurrent Writes to the Same Key Do Not Corrupt the Data
- Expiration and TTL
-- Especially the ability to Omit a Value and TTL to Renew a Key
- Crash Durability
-- Especially All Data Survives Repeated Hard Crashes

## RamCourt current features

- Multinode cluster with host and rack ID’s
- Multi-table support
- Persistence on single-node without data sharing (black-box crash tests pass)

## Minimum Viable Product Goals
- Single node architecture than can scale to multiple nodes
- Backup-Designation with Write acknowledged
- Crash Recovery on an entire node verified (This INCLUDES data-sharing. If a Master owner is killed, the read is recovered, with a new owner showing same value and version)

- Order of work: (1) message-passing workers in one process, tests still green, (2) backups and acks, (3) the kill-a-master test

## Reach Goals
I haven't thought thru most of these yet, but they're part of the plan...

- Subscription updates for keys
- Fixed table schemas and attribute-versions
- Coordination Election & Consensus
- Log Representation
- Log Compaction
- Log Cleanup

# Minimal Architecture for RamCourt

## Worker Outline
Ingress Worker -> Definitive in-point to RamCourt, Takes incoming requests and selects appropriate worker to handle req

Egress Workers -> Definitive out-point to Ramcourt, Prepares egress requests

Coordinator -> Decides who owns which table

Table Worker(s) AKA Judges -> Acts on requests for a specific table and makes final decisions, Also performs cleanup and maintenance on that table

Each judge is responsible for designating backup workers (ie backup judges).

## Tests Drive the Architecture!!!

- No more global lock for the table! (No lock to poison) And we want more "concurrency" than before, and to test for it.

- Communication between workers will no longer be locks. It is instead message queues. This permits simulating a network with injested delays, drops, and crashes.

- No more persist everything all at once. I am introducing a "Tape Segment" for Tables, this permits a simpler manner of "describing the test" by representing the state in memory and on disk in a uniform manner.

-- In more detail: Each Table is represented as an append-only write-ahead log file, also known as a "tape segment". Once the tape locks, it cannot be appended. Compaction permits creating a new tap segment from an older one. Tape segments in memory and on disk should be represented in as identical manner as possible to simplify debugging. This mimics the log segment behavior used by RAMCloud in many ways.

- There must be a coordinator to decide which Judge gets which table, but at least for MVP, I won't worry about multiple coordinators and elected coordinators.

## About Multinode

- After behavior is verified on single node, I will transition to multinode cluster.

- Ie, "one process, many workers" first, then "many processes"

# Open Questions

## distributed testing
- There have been examples in the past of transitioning a single-node architecture to a multiple node one for distrib systems.

- BIG ASK: What kind of transitions or changes commonly need to be accounted on multi-node scenarios that aren't an issue for single-node? Ie, name one thing that bit you moving from one process to many.

## attribute versions
- RamCourt currently has: t1:k1 (keys within tables). t1 has a table-version. k1 has a key-version. You must know the key-version to update/delete the key. You must know the table-version to "chuck" the table. Updating key-version changes the table-version. Updating table-version does NOT change the key-version.

- Suppose I introduce schemas for tables with attributes and types. This means you have t1:k1:a1 and t1:k1:a2. Should I take versions on tables and keys "one step farther" and introduce attribute-versions? This relates to the Reach Goal for "Fixed table schemas and attribute-versions"

- If I do, a client can update t1:k1:a1 without needing to care about anything else in t1:k1. 

- Two clients can also update t1:k1:a1 and t1:k1:a2 indepdent of each other. 

- But updating t1:k1:a1 successfully means any clients updating t1:k1 need to know the new version.

- BIG ASK: Would introducing this mechanism be helpful???

## cleaner placement
- My proposed architecture forces the judge owning a table to be responsible for all cleaning on that table. Meaning, if a cleaning is ongoing, requests for reads/writes on that table have to wait for cleaning to finish. This might be good enough for MVP, but I'm more worried about it's feasibility for the longterm...

- BIG ASK: is it a good idea to have requests on a table interrupted when cleaning is going on? Or would it be better to provide a "temporary servicable access" for a table while cleaning is ongoing?

## reading group
- Suppose I start a reading group for RamCourt and RAMCloud (the key-value store than insired RamCort). This group will likely have different emphasis than that of other current reading groups.

- BIG ASK: which papers to explore first? (Candidates include: The original RAMCloud paper, RIFL paper, Raft paper)

# Appendix

Kent Beck Hat:

Test first for rules you can state precisely

- RamCourt via clstr currently supports these tests:
-- API behavior
--- Especially Concurrent Writes to the Same Key Do Not Corrupt Data
-- expiration and TTL
--- Especially Can Omit Value and TTL to Renew
-- crash durability
--- Especially All Data Survives Repeated Hard Crashes

Jack Sparrow Hat:
Test after for things you're still discovering

Schema for data
Right now: Table version & Key version
Adding: Attribute version

Given t1:k1:a1 and t1:k1:a2, if updating attribute a2 changes the key's version, does that invalidate a client's version for a1?

Not sure what those tests look like for a proper distributed system.

Ofer hat:

Always keep at least one black-box test 

Tests mentioned previously count here, and also...

- Creating tables with schemas (sticking to simple types and attributes for now, no external keys)
- Verifying versions for attributes trigger version changes on keys and tables
- Life-checks and tape playbacks due to zombies
- Node goes down and coordinator catches this and initiates recovery

RamCourt needs to permit "playback" of the tape as recovery for a limited time window. 

Zombie detection is dealt via rising owner number that backups and clients check. 


Multiple Coordinator workers -> Will need to build a Raft consensus btw them. Elected coordinator is Responsible for global table-designation, life checks, and initiating recovery.

Once we confirm this system works for a single machine, we can start creating a proper distributed multiple-machine communication that mimics the worker behaviors on a single system!!!

Terms used here:
- client: application calling RamCourt
- ingress: request coming into a RamCourt server
- table worker: worker operating on a specific table for RamCourt
- backups: additional copies of the data so that if a node goes down we don't lose the data 
- coordinator: entity designating which server gets which table
- version guard: RamCourt is built on a requirement that you must know the version of the key before being permitted to change the value
- zombie: server instance that thinks it is still part of the RamCourt cluster but in fact has been delisted

## (**) Origin Story

- Daniel used his work on molecular physics to come up with a solution between RAMCloud and nfapp that outdid anything I could come up "starting at code and memory buffers" all day...

- He explain his idea, but didn't have time to implement.

- I grabbed the torch implement it for him (between nfapp and RAMCloud), and included tests to verify behavior was correct for all relevant scanerios customers cared about.

- CTO (Eric Keller) saw our work and filed patent for related changes with single-judge on a distributed network, making us two coauthors

- RAMCloud had version assumptions optional. For RamCourt, we are "capturing" the nfapp-RAMCloud interaction into a single-product. 

- RamCourt answers the question: What if correct assumptions are now MANDATORY in the key-value storage itself?


