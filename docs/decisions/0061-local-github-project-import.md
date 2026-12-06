# ADR 0061 · Local GitHub project import

Accepted on 2026-12-06 in the owner-approved first delivery.

The native project picker uses the existing GitHub CLI session for GitHub.com.
The Host reads bounded repository metadata on demand. It checks the exact account
and repository again before cloning a selected repository over HTTPS. Git uses the
GitHub CLI credential helper for that process. Credentials and repository listings
stay outside the canonical log and Cloud projection.

The owner chooses a local parent. Import retries can reuse a matching checkout.
Existing Git workspace registration and project link receipts own the durable
change. If linking becomes stale during a clone, the checkout remains available
for an explicit retry. A repository import grants no work execution or remote
write authority.
