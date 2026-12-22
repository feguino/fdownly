import { useEffect, useState, type ReactNode } from 'react';
import { settingsStorage } from '@/lib/storage';
import type { ExtensionSettings } from '@/types';
import { DEFAULT_EXTENSION_SETTINGS } from '@/types';
import { CheckCircle2, Loader2, Plus, RotateCcw, X } from '@/components/icons';
import { Button, IconButton, Input, Switch } from '@/components/ui';
import { PairingSection } from './PairingSection';
import { Card } from './Card';
import { usePageLanguage } from '@/components/usePageLanguage';
import { LANGUAGES } from '@/lib/language';
import { normalizeSiteRule } from '@/lib/site-rules';
import { t } from '@/lib/ui-text';

export default function App() {
  const language = usePageLanguage();
  const [settings, setSettings] = useState<ExtensionSettings | null>(null);
  const [saved, setSaved] = useState(false);
  const [newSite, setNewSite] = useState('');
  /** The rule that was refused. */
  const [siteError, setSiteError] = useState<string | null>(null);
  const [newPattern, setNewPattern] = useState('');

  useEffect(() => {
    settingsStorage.get().then(setSettings);
  }, []);

  useEffect(() => {
    document.title = t('options.pageTitle');
  }, [language]);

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
      setSiteError(newSite.trim());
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
        <Loader2 className="h-6 w-6 animate-spin" />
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
              <h1 className="text-xl font-semibold tracking-tight">{t('options.title')}</h1>
              <p className="text-sm text-muted-foreground">{t('options.intro')}</p>
            </div>
          </div>
        </header>

        <main className="mx-auto max-w-2xl space-y-4 px-6 py-6 pb-28">
          <PairingSection />

          <Card title={t('options.general')}>
            <Row label={t('options.enabled')} hint={t('options.enabledHint')}>
              <Switch checked={settings.enabled} onCheckedChange={(v) => updateSetting('enabled', v)} aria-label={t('options.enabled')} />
            </Row>
            <Row label={t('options.intercept')} hint={t('options.interceptHint')}>
              <Switch checked={settings.autoIntercept} onCheckedChange={(v) => updateSetting('autoIntercept', v)} aria-label={t('options.intercept')} />
            </Row>
            <Row label={t('options.fullscreen')} hint={t('options.fullscreenHint')}>
              <Switch checked={settings.showButtonInFullscreen ?? false} onCheckedChange={(v) => updateSetting('showButtonInFullscreen', v)} aria-label={t('options.fullscreen')} />
            </Row>
            <Row label={t('options.port')} hint={t('options.portHint')}>
              <Input
                type="number"
                value={settings.port}
                onChange={(e) => updateSetting('port', parseInt(e.target.value) || 7899)}
                aria-label={t('options.port')}
                className="w-28 shrink-0 tabular-nums"
              />
            </Row>
            <Row label={t('options.language')} hint={t('options.languageHint')}>
              <span className="inline-flex shrink-0 items-center gap-2 text-sm font-medium" lang={language}>
                <img src={`/flags/${LANGUAGES[language].flag}.svg`} alt="" className="h-3.5 w-5 rounded-sm ring-1 ring-current/10" />
                {LANGUAGES[language].nativeName}
              </span>
            </Row>
            <Row label={t('options.theme')} hint={t('options.themeHint')}>
              <select
                value={settings.theme}
                onChange={(e) => updateSetting('theme', e.target.value as ExtensionSettings['theme'])}
                aria-label={t('options.theme')}
                className="h-9 rounded-md border border-input bg-background px-3 text-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              >
                <option value="system">{t('options.themeSystem')}</option>
                <option value="light">{t('options.themeLight')}</option>
                <option value="dark">{t('options.themeDark')}</option>
              </select>
            </Row>
          </Card>

          <Card title={t('options.unavailable')}>
            <Row label={t('options.fallback')} hint={t('options.fallbackHint')}>
              <Switch checked={settings.fallbackToBrowser} onCheckedChange={(v) => updateSetting('fallbackToBrowser', v)} aria-label={t('options.fallback')} />
            </Row>
            <Row label={t('options.notifications')} hint={t('options.notificationsHint')}>
              <Switch checked={settings.showNotifications} onCheckedChange={(v) => updateSetting('showNotifications', v)} aria-label={t('options.notifications')} />
            </Row>
          </Card>

          <Card
            title={t('options.sites')}
            description={t('options.sitesIntro')}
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
                  aria-label={t('options.siteRule')}
                  aria-invalid={siteError !== null}
                  aria-describedby="site-rule-help"
                />
                <Button type="submit" variant="outline">
                  <Plus className="h-4 w-4" />
                  {t('options.addSite')}
                </Button>
              </form>
              {siteError && (
                <p className="mt-2 text-sm text-destructive" role="alert">
                  {t('options.siteInvalid', { rule: siteError })}
                </p>
              )}
              <dl id="site-rule-help" className="mt-3 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-[13px] text-muted-foreground">
                <dt><code dir="ltr" className="text-foreground">example.com</code></dt>
                <dd>{t('options.ruleHost')}</dd>
                <dt><code dir="ltr" className="text-foreground">*.example.com</code></dt>
                <dd>{t('options.ruleSub')}</dd>
                <dt><code dir="ltr" className="text-foreground">https://example.com</code></dt>
                <dd>{t('options.ruleHttps')}</dd>
                <dt><code dir="ltr" className="text-foreground">example.com/videos/*</code></dt>
                <dd>{t('options.rulePath')}</dd>
              </dl>
            </div>

            {settings.disabledSites.length === 0 ? (
              <p className="py-3 text-sm text-muted-foreground">{t('options.noSites')}</p>
            ) : (
              <ul>
                {settings.disabledSites.map((site) => (
                  <li key={site} className="flex items-center justify-between gap-3 py-2">
                    <span className="min-w-0 truncate text-sm">
                      <bdi>{site}</bdi>
                      {normalizeSiteRule(site) === null && (
                        <span className="ms-2 text-[13px] text-destructive">{t('options.ruleIgnored')}</span>
                      )}
                    </span>
                    <IconButton
                      icon={X}
                      label={t('options.remove', { name: site })}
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
            title={t('options.types')}
            description={t('options.typesIntro')}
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
                  aria-label={t('options.fileType')}
                />
                <Button type="submit" variant="outline">
                  <Plus className="h-4 w-4" />
                  {t('options.addType')}
                </Button>
                <IconButton icon={RotateCcw} label={t('options.resetTypes')} className="h-9 w-9" onClick={resetPatterns} />
              </form>

              {settings.interceptPatterns.length === 0 ? (
                <p className="mt-3 text-sm text-muted-foreground">{t('options.noTypes')}</p>
              ) : (
                <ul className="mt-3 flex flex-wrap gap-1.5">
                  {settings.interceptPatterns.map((pattern) => (
                    <li key={pattern} className="inline-flex items-center gap-0.5 rounded-md bg-secondary py-0.5 pe-0.5 ps-2 text-[13px] text-secondary-foreground">
                      <bdi dir="ltr">{pattern}</bdi>
                      <button
                        type="button"
                        onClick={() => removePattern(pattern)}
                        className="inline-flex h-5 w-5 items-center justify-center rounded text-muted-foreground transition-colors hover:bg-destructive/15 hover:text-destructive focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                        aria-label={t('options.remove', { name: pattern })}
                        title={t('options.remove', { name: pattern })}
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
            <Button onClick={() => void handleSave()}>{t('options.save')}</Button>
            <Button variant="ghost" onClick={handleReset}>
              {t('options.reset')}
            </Button>
            {saved && (
              <span className="ms-auto flex items-center gap-1.5 text-sm text-success" role="status">
                <CheckCircle2 className="h-4 w-4" />
                {t('options.saved')}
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
