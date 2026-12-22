# Website

The FDownly website, built with [Next.js](https://nextjs.org) as a static site:
`pnpm build` writes plain HTML, CSS and JavaScript to `out/`, which any static
host (GitHub Pages, Cloudflare Pages) can serve without a server.

Run these commands from `apps/next` with Node.js 24 and pnpm 9 after installing dependencies at the repository root.

## Develop

```bash
pnpm dev
```

Open [http://localhost:3000](http://localhost:3000). Pages are in `src/app`
and the text and links they show are in `src/data`.

## Build

```bash
pnpm build
```

The download pages read the latest GitHub release while the site is built, so
rebuild the site after each release to show the new version and files. Set
`GITHUB_TOKEN` (see `.env.example`) if the GitHub API rate limit gets in the way.

## Preview the build

```bash
pnpm serve
```

Serves `out/` on [http://localhost:4173](http://localhost:4173), the way a
static host would. Opening the HTML files directly from disk does not work,
because the pages load their scripts and styles from `/_next/`.

## Translations

The site is in English, Spanish (`/es/`) and French (`/fr/`). The text is in
`src/i18n/messages/`: `en.ts` defines every string, and `es.ts` and `fr.ts` must
have the same keys, so the build fails if a translation is missing. The pages
themselves are in `src/components/pages/`; the route files under `src/app/` and
`src/app/[locale]/` only pick the language.

The docs pages, in `src/components/pages/docs/`, hold their English text. Their
translations are in `src/i18n/docs/es.ts` and `fr.ts`, looked up by that English
text. When you add or change a text, update its entry in both files, or the build
fails. The code examples are in English in every language.

## Update the app screenshots

The home page shows screenshots of the desktop app from `public/screenshots/`,
in light and dark. When the app's interface changes, take them again:

```bash
pnpm --filter @fdownly/desktop dev   # in one terminal: the app's interface on :1420
pnpm screenshots                   # in apps/next
```

The script opens the interface in a headless Chrome or Edge, fills it with
sample downloads and saves `app-detailed-*.webp` and `app-list-*.webp`, and the
README's `docs/images/list-light.png` and `detailed-dark.png`. Set
`BROWSER_PATH` if it does not find your browser.
