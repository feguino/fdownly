"use client";

import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Separator } from "@/components/ui/separator";
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@/components/ui/tooltip";
import {
  IconBrandWindows,
  IconBrandApple,
  IconBrandLinux,
  IconDownload,
  IconExternalLink,
  IconBrandChrome,
  IconBrandFirefox,
  IconTerminal2,
  IconCopy,
  IconCheck,
} from "@/components/icons";
import type { ReleaseInfo } from "@/data/downloads";
import { getPlatformGroups, getExtensionDownloads, formatBytes } from "@/data/downloads";
import { LocalLink } from "@/components/local-link";
import { siteConfig } from "@/data/site";
import { useEffect, useState, useRef, useCallback, type ComponentType } from "react";
import { cn } from "@/lib/utils";
import { localeTags } from "@/i18n";
import { useI18n } from "@/i18n/provider";

/* ---------- OS detection ---------- */
function detectOS(): "windows" | "mac" | "linux" {
  if (typeof window === "undefined") return "windows";
  const ua = navigator.userAgent.toLowerCase();
  if (ua.includes("mac")) return "mac";
  if (ua.includes("linux")) return "linux";
  return "windows";
}

/* ---------- Tab config ---------- */
type OsId = "windows" | "mac" | "linux";

const tabs: {
  id: OsId;
  label: string;
  icon: ComponentType<{ className?: string }>;
}[] = [
  { id: "windows", label: "Windows", icon: IconBrandWindows },
  { id: "mac", label: "macOS", icon: IconBrandApple },
  { id: "linux", label: "Linux", icon: IconBrandLinux },
];

/* ---------- Props ---------- */
interface DownloadSectionProps {
  release: ReleaseInfo | null;
  /** Lock to a single OS — hides tab switcher */
  forOS?: "windows" | "mac" | "linux";
  compact?: boolean;
}

export function DownloadSection({ release, forOS, compact = false }: DownloadSectionProps) {
  const { t, locale } = useI18n();
  const [activeTab, setActiveTab] = useState(forOS ?? "windows");
  const [copied, setCopied] = useState(false);
  const tabsRef = useRef<HTMLDivElement>(null);
  const [indicatorStyle, setIndicatorStyle] = useState<React.CSSProperties>({});

  /* Auto-detect OS on mount (only when not locked to a specific OS) */
  useEffect(() => {
    if (!forOS) setActiveTab(detectOS());
  }, [forOS]);

  /* Animated tab indicator */
  useEffect(() => {
    if (forOS) return;
    const container = tabsRef.current;
    if (!container) return;
    const activeEl = container.querySelector<HTMLButtonElement>(`[data-tab="${activeTab}"]`);
    if (!activeEl) return;
    setIndicatorStyle({
      width: activeEl.offsetWidth,
      height: activeEl.offsetHeight,
      transform: `translateX(${activeEl.offsetLeft}px)`,
    });
  }, [activeTab, forOS]);

  const groups = getPlatformGroups(release, t.downloads);
  const extensions = getExtensionDownloads(release);

  const activeGroup = groups.find(
    (g) => g.platform.toLowerCase().replace("macos", "mac") === activeTab
  );

  const handleCopyNote = useCallback((note: string) => {
    navigator.clipboard.writeText(note);
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  }, []);

  return (
    <div className={cn("w-full space-y-6", !compact && "mx-auto max-w-xl")}>
      {/* Version badge */}
      {release && (
        <p className={cn("text-sm text-muted-foreground", !compact && "text-center")}>
          {t.downloads.version}{" "}
          <span className="font-medium text-foreground tabular-nums">{release.version}</span>
          {release.publishedAt &&
            t.downloads.released(
              new Date(release.publishedAt).toLocaleDateString(localeTags[locale], { dateStyle: "long" })
            )}
        </p>
      )}

      {/* ──── Tab Switcher ──── */}
      {!forOS && (
        <div
          ref={tabsRef}
          className={cn("relative flex w-fit rounded-lg border bg-muted p-1", !compact && "mx-auto")}
        >
          {/* Animated background pill */}
          <div
            className="absolute top-1 left-0 rounded-md bg-background shadow-sm ring-1 ring-border transition-all duration-300 ease-out motion-reduce:transition-none"
            style={indicatorStyle}
          />

          {tabs.map((tab) => {
            const Icon = tab.icon;
            const isActive = activeTab === tab.id;
            return (
              <button
                key={tab.id}
                data-tab={tab.id}
                onClick={() => setActiveTab(tab.id)}
                className={cn(
                  "relative z-10 flex flex-col items-center gap-1 rounded-md px-5 py-2.5 text-xs font-medium transition-colors sm:flex-row sm:gap-2 sm:px-6 sm:text-sm",
                  isActive
                    ? "text-foreground"
                    : "text-muted-foreground hover:text-foreground/70"
                )}
              >
                <Icon className="h-5 w-5 shrink-0" />
                <span>{tab.label}</span>
              </button>
            );
          })}
        </div>
      )}

      {/* ──── Download cards for active OS ──── */}
      {activeGroup && (
        <div className="space-y-2">
          {activeGroup.downloads.map((dl, i) => (
            <Card
              key={i}
              className="group py-0 transition-colors hover:bg-selected"
            >
              <CardContent className="flex items-center gap-4 p-4">
                <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg tile-slate">
                  <IconDownload className="h-5 w-5" />
                </div>
                <div className="flex-1 min-w-0">
                  <p className="text-sm font-medium">{dl.label}</p>
                  {dl.asset && (
                    <p className="truncate text-xs text-muted-foreground tabular-nums">
                      {dl.asset.name}, {formatBytes(dl.asset.size)}
                    </p>
                  )}
                  {!dl.asset && (
                    <p className="text-xs text-muted-foreground">{t.downloads.notInRelease}</p>
                  )}
                </div>
                {dl.asset ? (
                  <a href={dl.asset.url} download>
                    <Button size="sm" className="gap-1.5 shrink-0">
                      <IconDownload className="h-3.5 w-3.5" />
                      <span className="hidden sm:inline">{t.downloads.download}</span>
                      <span className="sm:hidden">{dl.fileType}</span>
                    </Button>
                  </a>
                ) : (
                  <a href={siteConfig.github.releases} target="_blank" rel="noopener">
                    <Button size="sm" variant="outline" className="gap-1.5 shrink-0">
                      <IconExternalLink className="h-3.5 w-3.5" />
                      GitHub
                    </Button>
                  </a>
                )}
              </CardContent>
            </Card>
          ))}

          {/* macOS unsigned-app note */}
          {activeGroup.note && (
            <div className="rounded-lg border bg-muted px-4 py-3">
              {activeGroup.noteLabel && (
                <p className="mb-2 text-xs text-muted-foreground">{activeGroup.noteLabel}</p>
              )}
              <div className="flex items-center gap-3">
              <IconTerminal2 className="h-4 w-4 shrink-0 text-muted-foreground" />
              <code className="flex-1 text-xs font-mono text-foreground">{activeGroup.note}</code>
              <TooltipProvider>
                <Tooltip>
                  <TooltipTrigger asChild>
                    <Button
                      variant="ghost"
                      size="icon"
                      className="h-7 w-7 shrink-0"
                      onClick={() => handleCopyNote(activeGroup.note!)}
                      aria-label={t.downloads.copyCommand}
                    >
                      {copied ? (
                        <IconCheck className="h-3.5 w-3.5 text-success" />
                      ) : (
                        <IconCopy className="h-3.5 w-3.5" />
                      )}
                    </Button>
                  </TooltipTrigger>
                  <TooltipContent>{t.downloads.copyCommand}</TooltipContent>
                </Tooltip>
              </TooltipProvider>
              </div>
            </div>
          )}
        </div>
      )}

      {/* ──── Browser Extensions ──── */}
      {!compact && (
        <>
          <Separator />
          <div>
            <h3 className="text-sm font-semibold mb-3">{t.downloads.browserExtension}</h3>
            <p className="mb-3 text-sm text-muted-foreground">
              {t.downloads.bundledExtension}{" "}
              <LocalLink href="/docs/extension" className="text-primary underline underline-offset-4">
                {t.home.extension.setup}
              </LocalLink>
            </p>
            {extensions.some((ext) => !ext.asset) && (
              <a href={siteConfig.github.releases} className="text-sm text-primary underline">
                {t.footer.releases}
              </a>
            )}
            <div className="grid gap-2 sm:grid-cols-2">
              {extensions.filter((ext) => ext.asset).map((ext, i) => {
                const Icon = ext.browser.includes("Firefox")
                  ? IconBrandFirefox
                  : IconBrandChrome;
                return (
                  <Card key={i} className="py-0 transition-colors hover:bg-selected">
                    <CardContent className="flex items-center gap-3 p-3">
                      <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-muted">
                        <Icon className="h-4 w-4 text-muted-foreground" />
                      </div>
                      <div className="flex-1 min-w-0">
                        <p className="text-sm font-medium">{ext.browser}</p>
                        {ext.asset && (
                          <p className="text-xs text-muted-foreground tabular-nums">
                            {formatBytes(ext.asset.size)}
                          </p>
                        )}
                      </div>
                      <div className="flex gap-1.5">
                        {ext.asset && (
                          <a href={ext.asset.url} download>
                            <Button size="sm" className="text-xs gap-1 h-8">
                              <IconDownload className="h-3 w-3" />
                              .zip
                            </Button>
                          </a>
                        )}
                      </div>
                    </CardContent>
                  </Card>
                );
              })}
            </div>
          </div>
        </>
      )}
    </div>
  );
}
