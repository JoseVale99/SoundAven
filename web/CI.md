# Website CI and deployment

The native Rust workflow runs on changes to native code, dependencies, packaging and native test scripts. Web-only changes run the Website workflow: install Node dependencies, compile Vite, run web-only checks, and upload the static `soundaven-website` artifact. A change to `src/look.rs` affects both the desktop and web palette and therefore runs both.

The production build intentionally excludes local installer files. Local development can still preview local packages with `npm run dev`. Windows availability is verified from public GitHub release assets. Linux falls back to its approved Pages-hosted candidate when the public API is unavailable or has no compatible Linux assets.

## Optional automatic Cloudflare Pages upload

The existing `soundaven` Pages project uses Direct Upload; keep its domain and DNS intact. The Website workflow can deploy its static artifact without compiling Rust.

1. In the correct Cloudflare account, confirm the existing project's production branch.
2. Create an API token scoped to that account with **Cloudflare Pages: Edit** only, following [Cloudflare's Direct Upload CI instructions](https://developers.cloudflare.com/pages/how-to/use-direct-upload-with-continuous-integration/).
3. Save the API token and account ID in GitHub Actions repository secrets named `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID`. Never place them in the frontend, commit, or chat.
4. Set the GitHub Actions repository variable `SOUNDAVEN_PAGES_BRANCH` to the confirmed production branch and then set `SOUNDAVEN_PAGES_DEPLOY` to `true` when ready to enable the production deployment.
5. Run Website manually from `main` or push a web change. The deploy job uses only the built artifact, never the repository root. Check the result in Pages and at https://soundaven.dev.ar/.

Without opt-in, the workflow builds an artifact and does not touch Cloudflare. Pull requests never deploy. The Linux candidate may be served on Pages while the repository is private: the production deploy job downloads only the explicitly named private prerelease assets in `published-linux.json`, verifies their exact sizes and SHA-256 hashes, and publishes those files and the accompanying source archive. Unapproved files and locally built packages are not copied. The final public repository/release remains a separate decision.

## Download metrics

Pages advanced-mode Worker routes only downloads and the aggregate API; it uses the existing production D1 binding `DOWNLOADS_DB` to `soundaven-downloads`. Apply `db/download-counts.sql` once if provisioning another database. Counters store package version, package format and count; no individual visitor identifiers, IPs, cookies or raw request logs are written by the application. GET responses starting a transfer (not HEAD, prefetch, nonzero range resumes, checksum or source archives) increment asynchronously; retries and repeated downloads may count more than once. Counts start when enabled, not retroactively. Database failures do not block static file serving.

Public GitHub asset downloads link directly to GitHub and show its per-asset download_count. Cloudflare D1 counters show only downloads initiated through Pages; these are never summed with GitHub counts. Neither metric represents unique people.
