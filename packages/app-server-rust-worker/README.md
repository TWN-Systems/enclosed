# Private Rust notes data plane (opt-in candidate)

This Apache-2.0 extension to Enclosed keeps the original upstream browser/CLI encryption and attribution intact. It handles the existing encrypted note envelope, not note decryption. Do not deploy as a public Worker or enable without validated authority, capacity and data-retention controls.

The existing Hono gateway is the only intended caller. The new route is disabled by default; it is for a single isolated authenticated Enclosed instance only. New notes require an authenticated creator, integer TTL 600–2,592,000s, a maximum 1,048,576-byte encrypted payload and bounded request body. No-expiration stays off by default. A one-note SQLite Durable Object performs read/expiry/consume without an await inside its storage transaction. Repeatable public links and deliberately one-time links are distinct; consumption is at-most-once, not guaranteed delivery. Existing note IDs are not migrated or rewritten. Do not route uncertain operations back to the other backend.

The gateway's instance authentication is not a Webfold multi-tenant identity/recipient policy. A canonical SaaS launch additionally requires verified tenant and recipient scope, abuse and aggregate capacity limits, private binding and endpoint admission, secret-safe telemetry, explicit provider retention/deletion terms, and independent release approval. This is not a production service announcement. No production bindings, credentials, account identifiers, routes or environment configuration are included.

## Native contract and local runtime gates

Run locked `cargo test` in this package, then build the exact locked wasm32 target and the matching Worker runtime glue. The isolated native contract was freshly tested with pinned serde 1.0.230/serde_json 1.0.157: **5 unique tests passed**, including authenticated create, TTL bounds/expiry equality and overflow, encrypted-envelope validation and exact payload limits. The preceding identical runtime source passed a raw 1,535,023-byte WASM release build, but the deployable bundle and Workerd persistence/concurrency/expiry tests have not been qualified.

The repository's runtime-tests/real-client.mjs uses only local Workerd and synthetic inputs. Execute from a locally built upstream SDK package with a disposable local Worker binding and storage directory. Validate real SDK encryption/read, concurrent one-time retrieval, expiry and restart persistence, no authorization or capability logging leaks. No public installation or deployment is implied by this candidate.

Source compatibility: the original public Enclosed client/API schema is unchanged. The Apache-2.0 license and upstream contributor notices remain at repository root.
