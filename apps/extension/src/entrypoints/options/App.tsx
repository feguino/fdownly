import { useEffect, useState, type ReactNode } from 'react';
import { settingsStorage } from '@/lib/storage';
import type { ExtensionSettings } from '@/types';
import { DEFAULT_EXTENSION_SETTINGS } from '@/types';
import { CheckCircle, Loader, Plus, RotateCcw, X } from '@/components/icons';
import { Button, IconButton, Input, Switch } from '@/components/ui';
import { PairingSection } from './PairingSection';
import { Card } from './Card';
import { normalizeSiteRule } from '@/lib/site-rules';

export default function App() {
  const [settings, setSettings] = useState<ExtensionSettings | null>(null);
  const [saved, setSaved] = useState(false);
  const [newSite, setNewSite] = useState('');
  const [siteError, setSiteError] = useState<string | null>(null);
  const [newPattern, setNewPattern] = useState('');

  useEffect(() => {
    settingsStorage.get().then(setSettings);
  }, []);

  const isDark =
    settings?.theme === 'dark' ||
    (settings?.theme === 'system' && window.matchMedia('(prefers-color-scheme: dark)').matches);

  const handleSave = async () => {
    if (settings) {
      await settingsStorage.set(settings);
      setSaved(true);
      setTimeout(() => setSaved(false), 2000);
    }
  };

  const handleReset = () => {
    setSettings({ ...DEFAULT_EXTENSION_SETTINGS });
  };

  const updateSetting = <K extends keyof ExtensionSettings>(key: K, value: ExtensionSettings[K]) => {
    if (settings) setSettings({ ...settings, [key]: value });
  };

  const addDisabledSite = () => {
    if (!newSite.trim() || !settings) return;
    const rule = normalizeSiteRule(newSite);
    if (!rule) {
      setSiteError(`"${newSite.trim()}" isn't a valid rule. Use a host such as example.com, *.example.com or example.com/videos/*.`);
      return;
    }
    setSiteError(null);
    if (!settings.disabledSites.includes(rule)) {
      setSettings({ ...settings, disabledSites: [...settings.disabledSites, rule] });
    }
    setNewSite('');
  };

  const removeDisabledSite = (site: string) => {
    if (settings) setSettings({ ...settings, disabledSites: settings.disabledSites.filter((s) => s !== site) });
  };

  const addPattern = () => {
    if (newPattern.trim() && settings) {
      let pattern = newPattern.trim().toLowerCase();
      if (!pattern.startsWith('.') && !pattern.startsWith('*')) pattern = '.' + pattern;
      if (!settings.interceptPatterns.includes(pattern)) {
        setSettings({ ...settings, interceptPatterns: [...settings.interceptPatterns, pattern] });
      }
      setNewPattern('');
    }
  };

  const removePattern = (pattern: string) => {
    if (settings) {
      setSettings({ ...settings, interceptPatterns: settings.interceptPatterns.filter((p) => p !== pattern) });
    }
  };

  const resetPatterns = () => {
    if (settings) setSettings({ ...settings, interceptPatterns: DEFAULT_EXTENSION_SETTINGS.interceptPatterns });
  };

  if (!settings) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-ground text-muted-foreground">
        <Loader className="h-6 w-6 animate-spin" />
      </div>
    );
  }

  return (
    <div className={isDark ? 'dark' : ''}>
      <div className="min-h-screen bg-ground text-foreground">
        <header className="border-b bg-background">
          <div className="mx-auto flex max-w-2xl items-center gap-3 px-6 py-5">
            <img src="/icon/48.png" alt="" className="h-10 w-10" />
            <div>
              <h1 className="text-xl font-semibold tracking-tight">FDownly for your browser</h1>
              <p className="text-sm text-muted-foreground">Choose which downloads go to the FDownly app.</p>
            </div>
          </div>
        </header>

        <main className="mx-auto max-w-2xl space-y-4 px-6 py-6 pb-28">
          <PairingSection />

          <Card title="General">
            <Row label="Send downloads to FDownly" hint="Turn the extension on or off in this browser.">
              <Switch checked={settings.enabled} onCheckedChange={(v) => updateSetting('enabled', v)} aria-label="Send downloads to FDownly" />
            </Row>
            <Row label="Take over matching downloads" hint="Send downloads that match your file types without asking.">
              <Switch checked={settings.autoIntercept} onCheckedChange={(v) => updateSetting('autoIntercept', v)} aria-label="Take over matching downloads" />
            </Row>
            <Row label="Show the video button in fullscreen" hint="Keep the download button on top of videos playing in fullscreen.">
              <Switch checked={settings.showButtonInFullscreen ?? false} onCheckedChange={(v) => updateSetting('showButtonInFullscreen', v)} aria-label="Show the video button in fullscreen" />
            </Row>
            <Row label="App port" hint="The port FDownly listens on. Change it only if you changed it in the app.">
              <Input
                type="number"
                value={settings.port}
                onChange={(e) => updateSetting('port', parseInt(e.target.value) || 7899)}
                aria-label="App port"
                className="w-28 shrink-0 tabular-nums"
              />
            </Row>
            <Row label="Theme" hint="How the popup and this page look.">
              <select
                value={settings.theme}
                onChange={(e) => updateSetting('theme', e.target.value as ExtensionSettings['theme'])}
                aria-label="Theme"
                className="h-9 rounded-md border border-input bg-background px-3 text-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              >
                <option value="system">Match system</option>
                <option value="light">Light</option>
                <option value="dark">Dark</option>
              </select>
            </Row>
          </Card>

          <Card title="When FDownly isn't available">
            <Row label="Download in the browser instead" hint="If the app isn't running, the browser keeps the download.">
              <Switch checked={settings.fallbackToBrowser} onCheckedChange={(v) => updateSetting('fallbackToBrowser', v)} aria-label="Download in the browser instead" />
            </Row>
            <Row label="Show notifications" hint="Tell me when a download is sent to FDownly or stays in the browser.">
              <Switch checked={settings.showNotifications} onCheckedChange={(v) => updateSetting('showNotifications', v)} aria-label="Show notifications" />
            </Row>
          </Card>

          <Card
            title="Sites FDownly ignores"
            description="On these sites FDownly doesn't take over downloads, show video buttons or detect streams. Right-click commands still work."
          >
            <div className="py-3">
              <form
                className="flex gap-2"
                onSubmit={(e) => {
                  e.preventDefault();
                  addDisabledSite();
                }}
              >
                <Input
                  value={newSite}
                  onChange={(e) => {
                    setNewSite(e.target.value);
                    setSiteError(null);
                  }}
                  placeholder="example.com"
                  aria-label="Site rule"
                  aria-invalid={siteError !== null}
                  aria-describedby="site-rule-help"
                />
                <Button type="submit" variant="outline">
                  <Plus className="h-4 w-4" />
                  Add site
                </Button>
              </form>
              {siteError && (
                <p className="mt-2 text-sm text-destructive" role="alert">
                  {siteError}
                </p>
              )}
              <dl id="site-rule-help" className="mt-3 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-[13px] text-muted-foreground">
                <dt><code className="text-foreground">example.com</code></dt>
                <dd>Only that host, not www.example.com</dd>
                <dt><code className="text-foreground">*.example.com</code></dt>
                <dd>Its subdomains; add example.com too for the main site</dd>
                <dt><code className="text-foreground">https://example.com</code></dt>
                <dd>Only its HTTPS pages</dd>
                <dt><code className="text-foreground">example.com/videos/*</code></dt>
                <dd>Only pages under /videos/</dd>
              </dl>
            </div>

            {settings.disabledSites.length === 0 ? (
              <p className="py-3 text-sm text-muted-foreground">No sites yet. FDownly works everywhere.</p>
            ) : (
              <ul>
                {settings.disabledSites.map((site) => (
                  <li key={site} className="flex items-center justify-between gap-3 py-2">
                    <span className="min-w-0 truncate text-sm">
                      {site}
                      {normalizeSiteRule(site) === null && (
                        <span className="ms-2 text-[13px] text-destructive">Not a valid rule, ignored</span>
                      )}
                    </span>
                    <IconButton
                      icon={X}
                      label={`Remove ${site}`}
                      bordered={false}
                      className="text-muted-foreground hover:text-destructive"
                      onClick={() => removeDisabledSite(site)}
                    />
                  </li>
                ))}
              </ul>
            )}
          </Card>

          <Card
            title="File types to take over"
            description="With Take over matching downloads on, files ending in these go to FDownly. Add an extension such as .pdf or a pattern such as *.zip."
          >
            <div className="py-3">
              <form
                className="flex gap-2"
                onSubmit={(e) => {
                  e.preventDefault();
                  addPattern();
                }}
              >
                <Input
                  value={newPattern}
                  onChange={(e) => setNewPattern(e.target.value)}
                  placeholder=".pdf"
                  aria-label="File type"
                />
                <Button type="submit" variant="outline">
                  <Plus className="h-4 w-4" />
                  Add type
                </Button>
                <IconButton icon={RotateCcw} label="Restore the default file types" className="h-9 w-9" onClick={resetPatterns} />
              </form>

              {settings.interceptPatterns.length === 0 ? (
                <p className="mt-3 text-sm text-muted-foreground">No file types, so every download goes to FDownly.</p>
              ) : (
                <ul className="mt-3 flex flex-wrap gap-1.5">
                  {settings.interceptPatterns.map((pattern) => (
                    <li key={pattern} className="inline-flex items-center gap-0.5 rounded-md bg-secondary py-0.5 pe-0.5 ps-2 text-[13px] text-secondary-foreground">
                      {pattern}
                      <button
                        type="button"
                        onClick={() => removePattern(pattern)}
                        className="inline-flex h-5 w-5 items-center justify-center rounded text-muted-foreground transition-colors hover:bg-destructive/15 hover:text-destructive focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                        aria-label={`Remove ${pattern}`}
                        title={`Remove ${pattern}`}
                      >
                        <X className="h-3 w-3" />
                      </button>
                    </li>
                  ))}
                </ul>
              )}
            </div>
          </Card>
        </main>

        <div className="fixed inset-x-0 bottom-0 border-t bg-background/95 backdrop-blur">
          <div className="mx-auto flex max-w-2xl items-center gap-3 px-6 py-3">
            <Button onClick={() => void handleSave()}>Save changes</Button>
            <Button variant="ghost" onClick={handleReset}>
              Restore defaults
            </Button>
            {saved && (
              <span className="ms-auto flex items-center gap-1.5 text-sm text-success" role="status">
                <CheckCircle className="h-4 w-4" />
                Saved
              </span>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

function Row({ label, hint, children }: { label: string; hint: string; children: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-6 py-3">
      <div className="min-w-0">
        <p className="text-sm font-medium">{label}</p>
        <p className="text-[13px] text-muted-foreground">{hint}</p>
      </div>
      {children}
    </div>
  );
}
