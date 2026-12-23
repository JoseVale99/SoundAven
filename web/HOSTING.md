# SoundAven website hosting

The production site is static Vite HTML/CSS/JS with bilingual text and a
release-aware download dialog. Windows 11 x64 has been tested in development;
its public installer remains in preparation. The download dialog does not
invent a Windows asset or link to unsigned laboratory artifacts.

## Cloudflare Pages

- Repository: `JoseVale99/SoundAven`, with the website changes reviewed first.
- Root directory: `web`; framework: Vite; build command: `npm run build`.
- Output directory: `dist`; Node.js 24 (Vite 8).
- Do not supply a GitHub token to client-side code; the public release API
  will become available when the owner publishes actual releases.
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
