---
name: enclosed
description: Help a user create or open a private, expiring Enclosed note through the client-side encrypted application or locally installed CLI.
---

# Enclosed

Enclosed encrypts notes before upload, and the link fragment contains the key. A note link is a bearer secret. Reading a one-time note may irreversibly consume it.

- Confirm the intended instance and recipient before uploading any actual content. Never auto-install or default to a third-party host. Check the configured instance with `enclosed config get instance-url`; do not change it without authorization.
- Prefer the browser UI or an audited local client for real secrets. Keep plaintext, attachments, passwords and complete note URLs out of model prompts, tool transcripts, process arguments, telemetry, shell history and Git.
- Never open a one-time note to check that it works, and never pass its URL to another service, preview bot, or search engine. If a real secret must be handled, ask the user to take over the local client. A password passed via an environment variable expanded into a CLI argument is still visible as an argument.
- Do not send notes to recipients without explicit authorization. Do not claim server-side deletion from a recipient's device.
- The legacy CLI sends the encrypted payload using its configured instance, and emits the full secret-bearing URL to stdout. The `view` command takes a link as a positional argument and emits plaintext. Use only in a trusted local session where output cannot be captured. Browser entry keeps the fragment out of HTTP requests.
- Avoid raw HTTP for creating plaintext. It does not carry out the same client-side encryption.

## Synthetic local test only

With an explicitly configured local test server, `enclosed --help`, `enclosed create --help`, `enclosed view --help` and `enclosed config --help` inspect command availability without creating or consuming notes. Use generated non-secret content for integration scenarios. Verify end-to-end encryption and expiry on the isolated test server; do not create live test notes.

## Webfold integration

Use an approved instance and client-side encryption. Expose only non-sensitive status and configuration to agents; a note ID, complete link, content, and encryption key are not artifact indexing or audit data. Keep note creation and consumption separate from generic search and memory.
