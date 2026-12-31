# SoundAven website hosting

The production site is static Vite HTML/CSS/JS with bilingual text and a
release-aware download dialog. Windows 11 x64 has been tested in development;
the download dialog verifies public Windows and Linux release assets independently and does not link to laboratory artifacts.

## Cloudflare Pages

- Repository: `JoseVale99/SoundAven`, with the website changes reviewed first.
- Root directory: `web`; framework: Vite; build command: `npm run build`.
- Output directory: `dist`; Node.js 24 (Vite 8).
- Do not supply a GitHub token to client-side code; the public release API
  is available from the public repository; no credentials are needed.
- `npm run build` intentionally excludes local unsigned binary packages.
  `npm run dev` enables the local development manifest only for local previews.
- Add the chosen custom subdomain in Cloudflare Pages first; then add the
  equivalent CNAME in the external DNS provider to the assigned `*.pages.dev`
  hostname. Do not change unrelated domains or nameservers. Verify HTTPS and
  the actual site once the domain is marked active.

See https://developers.cloudflare.com/pages/configuration/build-configuration/
and https://developers.cloudflare.com/pages/configuration/custom-domains/.

The site has since been deployed through Cloudflare Pages Direct Upload.
See [the deployment guide](../docs/README-cloudflare-dev-ar.md) for the
verified steps and the active domain.

For Git-connected production, append "&& node stage-published.mjs unused dist/downloads --github-links" to the build command. This preserves old Linux links as redirects to GitHub, without downloading assets during builds or duplicating download counts. Retain the existing D1 binding for historical metrics.
