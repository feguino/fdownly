# Translating FDownly

FDownly ships with a full internationalization (i18n) system. Translations live in
plain JSON files, so you don't need to be a programmer to contribute one — and
the app bundles every font it needs, so your language renders correctly offline.

Thank you for helping make FDownly usable in your language! ❤️

---

## How it works

- The desktop UI uses [i18next](https://www.i18next.com/) via `react-i18next`.
- Every catalog is a JSON file at
  `apps/desktop/src/i18n/locales/<code>/translation.json`.
- **English (`en`) is the source language.** Every other language mirrors its
  key structure. A missing key shows in English at run time, so nothing breaks
  while you work, but a finished translation has every key.
- The browser extension has its own, smaller catalogs in
  `apps/extension/src/locales/<code>/`: `ui.json` (popup, settings, right-click
  menu, notifications) and `page.json` (what it draws on web pages). It has no
  language setting: it always follows the app, so it needs every language the
  app has.
- Each language declares its text direction (LTR/RTL) and a default font in
  `apps/desktop/src/i18n/config.ts`.

---

## Add a new language

You need [Node.js](https://nodejs.org/) 24+ and [pnpm](https://pnpm.io/) 9+ installed.

1. **Pick your BCP-47 code** — e.g. `de` (German), `zh-CN` (Simplified Chinese),
   `ar` (Arabic), `es` (Spanish).

2. **Register the locale** in `apps/desktop/src/i18n/config.ts`:

   ```ts
   { code: "zh-CN", name: "Chinese (Simplified)", nativeName: "简体中文", flag: "cn", dir: "ltr", font: "cjk" },
   ```

   - `flag` is a lowercase country code. Add the corresponding SVG to both `apps/desktop/public/flags/` and `apps/extension/public/flags/`. For a site locale, add it to `apps/next/public/flags/` as well.
   - `dir` is `"rtl"` for Arabic/Persian/Hebrew, otherwise `"ltr"`.
   - `font` is a key from `apps/desktop/src/i18n/fonts.ts` (`geist`,
     `inter`, `vazirmatn`, `cjk`, or `system`). Pick the one that renders your script
     best, or add a new Fontsource font (see *Adding a font* below).

3. **Create the catalog.** Copy the English file as a starting point:

   ```bash
   cp -r apps/desktop/src/i18n/locales/en apps/desktop/src/i18n/locales/zh-CN
   ```

   Then translate the **values** (never the keys) in
   `apps/desktop/src/i18n/locales/zh-CN/translation.json`.

4. **Register the catalog** in `apps/desktop/src/i18n/index.ts`:

   ```ts
   import zhCN from "./locales/zh-CN/translation.json";
   // ...
   export const resources = {
     en: { translation: en },
     fa: { translation: fa },
     "zh-CN": { translation: zhCN },
   } as const;
   ```

5. **Translate the extension.** Copy `apps/extension/src/locales/en` to your code
   and translate both files. Register the language in
   `apps/extension/src/lib/language.ts`, `ui-text.ts` and `page-text.ts`. Use the
   same words as the app for its buttons and sections.

6. **Check your catalogs** from the repository root:

   ```bash
   pnpm check:locales
   ```

   It lists missing keys, keys that no longer exist and placeholders that don't
   match. The same check runs on every pull request, and a release needs every
   language to pass.

   > Don't use `pnpm i18n:extract` for this. It deletes keys that the code builds
   > at run time, such as `status.*`.

7. **Try it:** run the app (`pnpm tauri dev`), open **Settings ▸ General**,
   and pick your language. Then open a Pull Request. 🎉

---

## Translation tips

- Translate **values only**. Keys like `"settings.language"` must stay identical
  across every language.
- Keep placeholders intact: `"{{count}}"`, `"{{name}}"` are filled in at runtime.
- If you're unsure about a text, say so in the pull request.
- Plurals: copy the plural forms your language needs. English has `_one` and
  `_other`; Russian has `_one`, `_few`, `_many` and `_other`.
- Match the tone: short, clear, and consistent with how native apps speak.

## Adding a font

If your language needs a script the bundled fonts don't cover well:

1. Install a [Fontsource](https://fontsource.org/) package in `apps/desktop`,
   e.g. `pnpm add @fontsource-variable/noto-sans-arabic`.
2. `import` it and add an entry to `FONTS` in `apps/desktop/src/i18n/fonts.ts`.
3. Point your locale's `font` at the new key in `config.ts`.

Fonts are bundled at build time, so the app stays fully offline.
