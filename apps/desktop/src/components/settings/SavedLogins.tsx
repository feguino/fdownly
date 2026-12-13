import { useCallback, useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { toast } from 'sonner';
import { AlertTriangle, Eye, EyeOff, KeyRound, Lock, Pencil, Plus, ShieldCheck, Trash2 } from "@/components/ui/icons";

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { useCredentialsStore } from '@/stores/credentials';
import type { SiteCredential } from '@/types';

const EMPTY_FORM = { domain: '', protocol: 'https', username: '', password: '', notes: '', enabled: true };

function errorText(err: unknown): string {
  return String(err).replace(/^(Error: )?Invalid operation: /, '');
}

/**
 * Settings → Saved logins (issue #4). Passwords are write-only here: the
 * backend never sends them back, keeps them in the OS credential store when
 * it can, and an empty password field on edit keeps the saved one.
 */
export function SavedLogins() {
  const { t } = useTranslation();
  const {
    credentials,
    secureStorage,
    loadFromBackend,
    addCredential,
    updateCredential,
    deleteCredential,
  } = useCredentialsStore();

  const [showForm, setShowForm] = useState(false);
  const [editing, setEditing] = useState<SiteCredential | null>(null);
  const [form, setForm] = useState(EMPTY_FORM);
  const [reveal, setReveal] = useState(false);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    void loadFromBackend();
  }, [loadFromBackend]);

  const reset = useCallback(() => {
    setShowForm(false);
    setEditing(null);
    setForm(EMPTY_FORM);
    setReveal(false);
  }, []);

  const edit = (cred: SiteCredential) => {
    setEditing(cred);
    setForm({
      domain: cred.domain,
      protocol: cred.protocol,
      username: cred.username,
      password: '',
      notes: cred.notes || '',
      enabled: cred.enabled,
    });
    setShowForm(true);
  };

  const canSave = !!form.domain.trim() && !!form.username.trim() && (!!editing || !!form.password);

  const save = async () => {
    if (!canSave) return;
    setSaving(true);
    try {
      const base = {
        domain: form.domain,
        protocol: form.protocol,
        username: form.username,
        password: form.password, // empty on edit = keep the saved one
        notes: form.notes || null,
        enabled: form.enabled,
      };
      if (editing) {
        await updateCredential({ ...editing, ...base });
      } else {
        await addCredential({
          id: crypto.randomUUID(),
          ...base,
          created_at: new Date().toISOString(),
          last_used_at: null,
        });
      }
      reset();
    } catch (err) {
      toast.error(t('accounts.saveFailed'), { description: errorText(err) });
    } finally {
      setSaving(false);
    }
  };

  const remove = async (id: string) => {
    try {
      await deleteCredential(id);
    } catch (err) {
      toast.error(t('accounts.deleteFailed'), { description: errorText(err) });
    }
  };

  return (
    <div className="space-y-6">
      <div className="space-y-4">
        <div className="flex items-center justify-between">
          <h3 className="text-sm font-medium flex items-center gap-2">
            <KeyRound className="h-4 w-4" />
            {t('settings.savedLoginsTitle')}
          </h3>
          <Button
            variant="outline"
            size="sm"
            onClick={() => {
              reset();
              setShowForm(true);
            }}
          >
            <Plus className="h-4 w-4 mr-1" />
            {t('settings.addLogin')}
          </Button>
        </div>
        <p className="text-xs text-muted-foreground">{t('settings.savedLoginsDesc')}</p>

        {secureStorage === true && (
          <p className="flex items-start gap-2 text-xs text-muted-foreground">
            <ShieldCheck className="h-4 w-4 flex-shrink-0 text-success" />
            {t('accounts.storeOk')}
          </p>
        )}
        {secureStorage === false && (
          <div className="flex items-start gap-2 rounded-md border border-warning/30 bg-warning/5 px-3 py-2">
            <AlertTriangle className="h-4 w-4 flex-shrink-0 text-warning" />
            <p className="text-xs text-warning">{t('accounts.noStore')}</p>
          </div>
        )}

        {showForm && (
          <div className="border rounded-lg p-4 space-y-3 bg-muted/30">
            <h4 className="text-sm font-medium">{editing ? t('settings.editLogin') : t('settings.addNewLogin')}</h4>
            <div className="grid grid-cols-2 gap-3">
              <div className="space-y-1.5">
                <Label htmlFor="credDomain" className="text-xs">{t('settings.domain')}</Label>
                <Input
                  id="credDomain"
                  placeholder={t('settings.domainPlaceholder')}
                  value={form.domain}
                  onChange={(e) => setForm({ ...form, domain: e.target.value })}
                  className="h-8 text-sm"
                  spellCheck={false}
                />
              </div>
              <div className="space-y-1.5">
                <Label htmlFor="credProtocol" className="text-xs">{t('settings.protocol')}</Label>
                <Select value={form.protocol} onValueChange={(value) => setForm({ ...form, protocol: value })}>
                  <SelectTrigger id="credProtocol" className="h-8 text-sm">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="https">HTTPS</SelectItem>
                    <SelectItem value="http">HTTP</SelectItem>
                    <SelectItem value="ftp">FTP</SelectItem>
                    <SelectItem value="any">{t('accounts.anyProtocol')}</SelectItem>
                  </SelectContent>
                </Select>
              </div>
            </div>
            <p className="text-[11px] text-muted-foreground">{t('accounts.domainHint')}</p>
            {form.protocol !== 'https' && (
              <p className="flex items-center gap-1.5 text-[11px] text-warning">
                <AlertTriangle className="h-3 w-3" />
                {t('accounts.httpWarning')}
              </p>
            )}
            <div className="grid grid-cols-2 gap-3">
              <div className="space-y-1.5">
                <Label htmlFor="credUsername" className="text-xs">{t('settings.username')}</Label>
                <Input
                  id="credUsername"
                  placeholder={t('settings.usernamePlaceholder')}
                  value={form.username}
                  onChange={(e) => setForm({ ...form, username: e.target.value })}
                  className="h-8 text-sm"
                  autoComplete="off"
                />
              </div>
              <div className="space-y-1.5">
                <Label htmlFor="credPassword" className="text-xs">{t('settings.password')}</Label>
                <div className="relative">
                  <Input
                    id="credPassword"
                    type={reveal ? 'text' : 'password'}
                    placeholder={editing ? t('accounts.keepPassword') : t('settings.passwordPlaceholder')}
                    value={form.password}
                    onChange={(e) => setForm({ ...form, password: e.target.value })}
                    className="h-8 text-sm pr-8"
                    autoComplete="new-password"
                  />
                  <button
                    type="button"
                    onClick={() => setReveal((r) => !r)}
                    aria-label={reveal ? t('extraction.password.hide') : t('extraction.password.reveal')}
                    className="absolute right-2 top-1/2 -translate-y-1/2 text-muted-foreground hover:text-foreground"
                  >
                    {reveal ? <EyeOff className="h-3.5 w-3.5" /> : <Eye className="h-3.5 w-3.5" />}
                  </button>
                </div>
              </div>
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="credNotes" className="text-xs">{t('settings.notesOptional')}</Label>
              <Input
                id="credNotes"
                placeholder={t('settings.notesPlaceholder')}
                value={form.notes}
                onChange={(e) => setForm({ ...form, notes: e.target.value })}
                className="h-8 text-sm"
              />
            </div>
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2">
                <Switch
                  id="credEnabled"
                  checked={form.enabled}
                  onCheckedChange={(checked: boolean) => setForm({ ...form, enabled: checked })}
                />
                <Label htmlFor="credEnabled" className="text-xs cursor-pointer">{t('settings.enabled')}</Label>
              </div>
              <div className="flex gap-2">
                <Button variant="outline" size="sm" onClick={reset}>
                  {t('common.cancel')}
                </Button>
                <Button size="sm" onClick={save} disabled={!canSave || saving}>
                  {editing ? t('common.update') : t('common.save')}
                </Button>
              </div>
            </div>
          </div>
        )}

        <div className="space-y-2">
          {credentials.length === 0 ? (
            <div className="text-center py-8 text-muted-foreground">
              <KeyRound className="h-8 w-8 mx-auto mb-2 opacity-40" />
              <p className="text-sm">{t('settings.noLoginsTitle')}</p>
              <p className="text-xs mt-1">{t('settings.noLoginsHint')}</p>
            </div>
          ) : (
            credentials.map((cred) => (
              <div
                key={cred.id}
                className={`flex items-center justify-between p-3 rounded-lg border ${
                  cred.enabled ? 'bg-background' : 'bg-muted/50 opacity-60'
                }`}
              >
                <div className="flex-1 min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="text-sm font-medium truncate">{cred.domain}</span>
                    <span className="text-[10px] text-muted-foreground uppercase px-1.5 py-0.5 rounded bg-muted">
                      {cred.protocol === 'any' ? t('accounts.anyProtocol') : cred.protocol}
                    </span>
                    {!cred.enabled && (
                      <span className="text-[10px] text-muted-foreground px-1.5 py-0.5 rounded bg-muted">
                        {t('settings.disabled')}
                      </span>
                    )}
                  </div>
                  <div className="flex items-center gap-2 mt-0.5 text-xs text-muted-foreground">
                    <span className="truncate">{cred.username}</span>
                    <span>•</span>
                    {cred.stored_securely ? (
                      <span className="flex items-center gap-1" title={t('accounts.storedSecurely')}>
                        <Lock className="h-3 w-3" />
                        {t('accounts.storedSecurely')}
                      </span>
                    ) : (
                      <span className="flex items-center gap-1 text-warning">
                        <AlertTriangle className="h-3 w-3" />
                        {t('accounts.storedInDatabase')}
                      </span>
                    )}
                  </div>
                  {cred.notes && <p className="text-[11px] text-muted-foreground mt-0.5">{cred.notes}</p>}
                  {cred.last_used_at && (
                    <p className="text-[10px] text-muted-foreground mt-0.5">
                      {t('settings.lastUsed', { date: new Date(cred.last_used_at).toLocaleDateString() })}
                    </p>
                  )}
                </div>
                <div className="flex items-center gap-1 ml-2 flex-shrink-0">
                  <Button variant="ghost" size="icon" className="h-7 w-7" onClick={() => edit(cred)} aria-label={t('settings.editLogin')}>
                    <Pencil className="h-3.5 w-3.5" />
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon"
                    className="h-7 w-7 text-destructive hover:text-destructive"
                    onClick={() => void remove(cred.id)}
                    aria-label={t('accounts.removeLogin')}
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </Button>
                </div>
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
