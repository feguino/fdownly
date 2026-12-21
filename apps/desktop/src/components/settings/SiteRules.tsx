import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ChevronDown, Plus, SlidersHorizontal, Trash2 } from '@/components/ui/icons';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import type { ProxySettings, SiteHeader, SiteRule } from '@/types';

const EMPTY: SiteRule = { site: '', enabled: true, user_agent: null, headers: [], connections: null, proxy: null };

const headersToText = (headers: SiteHeader[]) => headers.map((h) => `${h.name}: ${h.value}`).join('\n');

/** One `Name: value` per line. */
function textToHeaders(text: string): SiteHeader[] {
  return text.split('\n').filter((line) => line.trim()).map((line) => {
    const colon = line.indexOf(':');
    return colon < 0
      ? { name: line.trim(), value: '' }
      : { name: line.slice(0, colon).trim(), value: line.slice(colon + 1).trim() };
  });
}

function RuleForm({ rule, id, onChange }: { rule: SiteRule; id: string; onChange: (rule: SiteRule) => void }) {
  const { t } = useTranslation();
  // As typed: a half-written line is not a header yet.
  const [headers, setHeaders] = useState(() => headersToText(rule.headers));
  const manual = rule.proxy?.mode === 'manual' ? rule.proxy : null;
  const setManual = (change: Partial<ProxySettings>) =>
    onChange({ ...rule, proxy: { mode: 'manual', ...manual, ...change } });

  return (
    <div className="space-y-4 border-t p-4">
      <div className="space-y-1.5">
        <Label htmlFor={`${id}-site`}>{t('siteRules.site')}</Label>
        <Input id={`${id}-site`} value={rule.site} placeholder="example.com" spellCheck={false} autoFocus={!rule.site}
          onChange={(e) => onChange({ ...rule, site: e.target.value })} />
        <p className="text-xs text-muted-foreground">{t('siteRules.siteHint')}</p>
      </div>
      <div className="space-y-1.5">
        <Label htmlFor={`${id}-connections`}>{t('siteRules.connections')}</Label>
        <Input id={`${id}-connections`} type="number" min={1} max={64} className="w-32" value={rule.connections ?? ''}
          placeholder={t('siteRules.asUsual')}
          onChange={(e) => {
            const n = parseInt(e.target.value);
            onChange({ ...rule, connections: n > 0 ? Math.min(64, n) : null });
          }} />
        <p className="text-xs text-muted-foreground">{t('siteRules.connectionsHint')}</p>
      </div>
      <div className="space-y-1.5">
        <Label htmlFor={`${id}-agent`}>User-Agent</Label>
        <Input id={`${id}-agent`} value={rule.user_agent ?? ''} placeholder={t('siteRules.asUsual')} spellCheck={false}
          onChange={(e) => onChange({ ...rule, user_agent: e.target.value || null })} />
      </div>
      <div className="space-y-1.5">
        <Label htmlFor={`${id}-headers`}>{t('siteRules.headers')}</Label>
        <textarea id={`${id}-headers`} rows={3} value={headers} placeholder="X-Api-Key: …" spellCheck={false}
          className="w-full rounded-md border border-input bg-background px-3 py-2 font-mono text-xs focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
          onChange={(e) => {
            setHeaders(e.target.value);
            onChange({ ...rule, headers: textToHeaders(e.target.value) });
          }} />
        <p className="text-xs text-muted-foreground">{t('siteRules.headersHint')}</p>
      </div>
      <div className="space-y-1.5">
        <Label id={`${id}-proxy`}>{t('settings.tabs.proxy')}</Label>
        <Select value={rule.proxy?.mode ?? 'app'}
          onValueChange={(mode) => onChange({
            ...rule,
            proxy: mode === 'app' ? null : { mode: mode as ProxySettings['mode'] },
          })}>
          <SelectTrigger aria-labelledby={`${id}-proxy`}><SelectValue /></SelectTrigger>
          <SelectContent>
            <SelectItem value="app">{t('siteRules.proxyApp')}</SelectItem>
            <SelectItem value="none">{t('settings.proxyNone.label')}</SelectItem>
            <SelectItem value="manual">{t('settings.proxyManual.label')}</SelectItem>
          </SelectContent>
        </Select>
        {manual && (
          <div className="grid gap-2 pt-1 sm:grid-cols-2">
            <Input className="sm:col-span-2" aria-label={t('siteRules.proxyAddress')} spellCheck={false}
              placeholder={t('settings.proxyExamplePlaceholder')} value={manual.http_proxy ?? ''}
              onChange={(e) => setManual({ http_proxy: e.target.value, https_proxy: e.target.value })} />
            <Input aria-label={t('settings.username')} placeholder={t('settings.username')} autoComplete="off"
              value={manual.username ?? ''} onChange={(e) => setManual({ username: e.target.value || undefined })} />
            <Input aria-label={t('settings.password')} placeholder={t('settings.password')} type="password"
              autoComplete="new-password" value={manual.password ?? ''}
              onChange={(e) => setManual({ password: e.target.value || undefined })} />
          </div>
        )}
      </div>
    </div>
  );
}

/** Settings ▸ Site rules. Changes are saved with the dialog, which shows why a rule is refused. */
export function SiteRules({ rules, onChange }: { rules: SiteRule[]; onChange: (rules: SiteRule[]) => void }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState<number | null>(null);
  const replace = (index: number, rule: SiteRule) => onChange(rules.map((r, i) => (i === index ? rule : r)));

  const summary = (rule: SiteRule) => [
    rule.connections && `${t('siteRules.connections')}: ${rule.connections}`,
    rule.user_agent && 'User-Agent',
    rule.headers.length > 0 && `${t('siteRules.headers')}: ${rule.headers.length}`,
    rule.proxy && t('settings.tabs.proxy'),
  ].filter(Boolean).join(' · ');

  return (
    <div className="space-y-4">
      <div className="flex items-start justify-between gap-4">
        <p className="text-sm text-muted-foreground">{t('siteRules.description')}</p>
        <Button variant="outline" size="sm" className="shrink-0"
          onClick={() => {
            onChange([...rules, EMPTY]);
            setOpen(rules.length);
          }}>
          <Plus className="me-1 h-4 w-4" />
          {t('siteRules.add')}
        </Button>
      </div>
      {!rules.length && (
        <div className="py-8 text-center text-muted-foreground">
          <SlidersHorizontal className="mx-auto mb-2 h-8 w-8 opacity-40" />
          <p className="text-sm">{t('siteRules.empty')}</p>
        </div>
      )}
      {rules.map((rule, i) => (
        // Rules have no id, and one can be renamed: the position is its key.
        <div key={`${rules.length}-${i}`} className="rounded-lg border bg-card">
          <div className="flex items-center gap-2 p-3">
            <button type="button" aria-expanded={open === i} onClick={() => setOpen(open === i ? null : i)}
              className="flex min-w-0 flex-1 items-center gap-2 text-start">
              <ChevronDown className={`h-4 w-4 shrink-0 text-muted-foreground transition-transform ${open === i ? 'rotate-180' : ''}`} />
              <span className={`min-w-0 ${rule.enabled ? '' : 'opacity-60'}`}>
                <span className="block truncate text-sm font-medium">{rule.site || t('siteRules.newRule')}</span>
                {summary(rule) && <span className="block truncate text-xs text-muted-foreground">{summary(rule)}</span>}
              </span>
            </button>
            <Switch checked={rule.enabled} aria-label={`${t('settings.enabled')}: ${rule.site}`}
              onCheckedChange={(enabled: boolean) => replace(i, { ...rule, enabled })} />
            <Button variant="ghost" size="icon" className="h-7 w-7 text-destructive hover:text-destructive"
              aria-label={`${t('common.remove')}: ${rule.site}`}
              onClick={() => {
                onChange(rules.filter((_, n) => n !== i));
                setOpen(null);
              }}>
              <Trash2 className="h-3.5 w-3.5" />
            </Button>
          </div>
          {open === i && <RuleForm id={`site-rule-${i}`} rule={rule} onChange={(r) => replace(i, r)} />}
        </div>
      ))}
    </div>
  );
}
