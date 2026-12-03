# How does the public demo prove a human without a third-party CAPTCHA?

- Date: 2026-11-29
- Feature: demo-sessions (`demo-sessions`)
- Status: accepted

## Question

How does the public demo prove a human without a third-party CAPTCHA?

## Decision

The session launcher issues its own proof-of-work challenge. The server signs
`challenge:expires:difficulty:address` with HMAC-SHA256 and sends the challenge,
expiry, difficulty and signature in the landing form. The browser finds a decimal
nonce such that `SHA-256(challenge:nonce)` has at least `difficulty` leading zero
bits, then submits the nonce with the signed fields.

`POST /start` verifies the expiry, the HMAC (constant time), the difficulty, the
leading-zero proof and the origin, rejects a challenge already redeemed, and only
then applies the per-address and global limits. The defaults are 18 bits and a
300-second challenge lifetime; a public listener requires at least 12 bits.

The implementation uses `sha2`, `hmac`, `hex` and `getrandom`; there is no
third-party CAPTCHA, no external script and no network call at solve time.

## Rationale

Turnstile coupled the demo to an external provider for a page whose only job is
to slow automated session creation. The proof-of-work scheme is small, runs on
already-trusted primitives, keeps the existing strict CSP (`script-src 'self';
worker-src 'self'`), and binds the challenge to the address, the expiry and the
difficulty so a client cannot pick easier parameters.

## Alternatives considered

- **ALTCHA** (`altcha` crate 1.1.0, MIT; `altcha` widget 3.7.0, MIT): the only
  mature self-hosted library with both server and client. Rejected for now: it
  adds a JavaScript widget and workers, needs CSP changes for the external
  distribution, and the Rust crate targets the v2 payload while the widget is
  v3, which would need a compatibility spike. Revisit if the official widget or
  its accessibility work becomes a requirement.
- **mCaptcha**: requires a separate service and Redis; too much for demo tooling.
- **hashcash**: designed for email headers, not browser forms.
- **pow_sha256 / pow-buster**: hash and solver utilities only; the challenge
  issuance and verification flow would still be bespoke.

## Consequences

- The demo keeps roughly 80 lines of challenge plumbing but does not reinvent
  the cryptography.
- The replay cache is in memory, so it assumes one launcher process; a restart
  invalidates outstanding challenges, which is acceptable for a demo.
- Difficulty stays a deployment knob; it must be benchmarked when the client
  hardware or the address limits change.
- The browser side needs a secure context: the public demo must be served over
  HTTPS, because WebCrypto is unavailable otherwise.
- `ANTHRACITE_POW_SECRET` must be at least 32 bytes when set; the launcher fails
  to start instead of falling back to predictable key material.
- No third-party availability, billing or privacy dependency remains on the
  session path.

## References

- Repository: janitochvvll2311/anthracite-panel
- `demo/sessions/src/main.rs` (`issue_challenge`, `valid_pow`, `verify_pow`)
- `demo/sessions/README.md`
