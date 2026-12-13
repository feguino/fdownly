import { getLatestRelease } from "@/data/downloads";
import { DownloadSection } from "@/components/download-section";
import { CodeBlock } from "@/components/code-block";
import { Separator } from "@/components/ui/separator";
import { Card, CardContent } from "@/components/ui/card";
import {
  IconBrandApple,
  IconBrandLinux,
  IconBrandWindows,
  IconDownload,
  IconShieldCheck,
  IconTerminal2,
} from "@/components/icons";
import { createMetadata, createOsMetadata } from "@/data/seo";
import { getMessages, type Locale } from "@/i18n";

export const downloadMetadata = (locale: Locale) => {
  const t = getMessages(locale).downloadPage;
  return createMetadata({ locale, title: t.metaTitle, description: t.metaDescription, path: "/download" });
};

export async function DownloadPage({ locale }: { locale: Locale }) {
  const release = await getLatestRelease();
  const m = getMessages(locale);
  const t = m.downloadPage;

  return (
    <div className="container mx-auto max-w-4xl px-4 py-16">
      <div className="text-center mb-10">
        <div className="flex items-center justify-center gap-2 mb-4">
          <IconDownload className="h-8 w-8 text-muted-foreground" />
        </div>
        <h1 className="text-3xl font-semibold tracking-tight">{t.title}</h1>
        <p className="mt-2 text-muted-foreground">{t.body}</p>
      </div>

      <DownloadSection release={release} />

      <Separator className="my-12" />

      <div className="max-w-2xl mx-auto">
        <h2 className="text-xl font-semibold mb-4">{t.installCommands}</h2>
        <CodeBlock id="install-commands" title={m.common.terminal} />
      </div>

      <Separator className="my-12" />

      <div className="max-w-2xl mx-auto">
        <h2 className="text-xl font-semibold mb-4">{t.cliFromSource}</h2>
        <CodeBlock id="cli-install" title={m.common.terminal} />
      </div>
    </div>
  );
}

type Os = "windows" | "mac" | "linux";

export const osDownloadMetadata = (os: Os, locale: Locale) => createOsMetadata(os, locale);

const osIcons = { windows: IconBrandWindows, mac: IconBrandApple, linux: IconBrandLinux };

export async function OsDownloadPage({ os, locale }: { os: Os; locale: Locale }) {
  const release = await getLatestRelease();
  const m = getMessages(locale);
  const t = m.osPages;
  const Icon = osIcons[os];

  return (
    <div className="container mx-auto max-w-4xl px-4 py-16">
      <div className="flex flex-col items-center text-center mb-10">
        <div className="flex h-14 w-14 items-center justify-center rounded-2xl bg-muted mb-4">
          <Icon className="h-7 w-7" />
        </div>
        <h1 className="text-3xl font-semibold tracking-tight">{t[os].title}</h1>
        <p className="mt-2 text-muted-foreground max-w-md">{t[os].body}</p>
      </div>

      <DownloadSection release={release} forOS={os} />

      {os === "windows" && (
        <div className="max-w-xl mx-auto mt-10">
          <Card>
            <CardContent className="p-4">
              <p className="text-sm font-medium mb-1">{t.windows.noteTitle}</p>
              <p className="text-sm text-muted-foreground">{t.windows.note}</p>
            </CardContent>
          </Card>
        </div>
      )}

      {os === "mac" && (
        <div className="max-w-xl mx-auto mt-10 space-y-4">
          <h2 className="text-lg font-semibold text-center">{t.mac.afterTitle}</h2>
          <div className="grid gap-3 sm:grid-cols-2">
            <Card>
              <CardContent className="flex items-start gap-3 p-4">
                <IconTerminal2 className="h-5 w-5 text-muted-foreground shrink-0 mt-0.5" />
                <div>
                  <p className="text-sm font-medium">{t.mac.quarantineTitle}</p>
                  <p className="text-sm text-muted-foreground mt-1">{t.mac.quarantine}</p>
                </div>
              </CardContent>
            </Card>
            <Card>
              <CardContent className="flex items-start gap-3 p-4">
                <IconShieldCheck className="h-5 w-5 text-muted-foreground shrink-0 mt-0.5" />
                <div>
                  <p className="text-sm font-medium">{t.mac.gatekeeperTitle}</p>
                  <p className="text-sm text-muted-foreground mt-1">{t.mac.gatekeeper}</p>
                </div>
              </CardContent>
            </Card>
          </div>
        </div>
      )}

      {os === "linux" && (
        <>
          <Separator className="my-10" />
          <div className="max-w-xl mx-auto">
            <h2 className="text-lg font-semibold mb-4 text-center">{t.linux.terminal}</h2>
            <CodeBlock id="install-commands" title={m.common.terminal} />
          </div>
        </>
      )}
    </div>
  );
}
