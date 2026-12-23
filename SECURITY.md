# Security policy

## Supported versions

Security fixes go into the latest release. Update before you report a problem, in case it is already fixed.

## Report a vulnerability

Do not open a public issue. Use GitHub's [private vulnerability reporting](https://github.com/thekozugroup/Current/security/advisories/new) on this repository.

Include:

- the version and operating system;
- steps to reproduce, or a proof of concept;
- what an attacker could do;
- relevant logs or files, with API keys and private text removed.

## What counts

- **API keys.** A key or secret header that reaches the database, a log, an error message, an export or an API response, or that is sent somewhere other than its own endpoint.
- **Local data.** A way to read, change or delete the database or `secrets.json` that the permissions of your user account should prevent.
- **MCP server.** A request that does something the tools do not offer, such as reaching files outside the data folder or exposing a key.
- **Prompt injection.** Text in a question, background, factor, event or post by a simulated person that makes Current leak a key, run something or act outside the simulation. Results returned over MCP include text written by models, so treat it as untrusted in the agent that reads it.

A simulated person saying something wrong, biased or off topic is a quality problem. Report it as a normal issue.

Keys in `secrets.json` are stored unencrypted and protected by file permissions. This is a known limit, described in [docs/providers.md](docs/providers.md#where-keys-are-stored).

## What to expect

This is a volunteer project, so there is no fixed response time and no bug bounty. We will tell you whether we can reproduce the problem, keep you updated while we work on a fix, publish an advisory when a release is ready and credit you if you want. Please give us time to release the fix before you disclose the problem.
