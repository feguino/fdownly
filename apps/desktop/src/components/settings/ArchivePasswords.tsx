import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { AlertTriangle, Eye, EyeOff, Pencil, Plus, Trash2 } from "@/components/ui/icons";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { useCredentialsStore, type RememberedArchivePassword } from "@/stores/credentials";
import { extractionError } from "@/stores/extraction";

type Editing = { key: string | null; name: string; password: string };

/**
 * Settings → Packages: passwords tried on encrypted archives. They live in the
 * OS credential store; one is read back only when the user asks to see or edit
 * it, and is kept in this component until hidden, saved or the page closes.
 */
export function ArchivePasswords() {
  const { t } = useTranslation();
  const entries = useCredentialsStore((s) => s.rememberedArchives);
  const secureStorage = useCredentialsStore((s) => s.secureStorage);
  const [editing, setEditing] = useState<Editing | null>(null);
  const [reveal, setReveal] = useState(false);
  const [saving, setSaving] = useState(false);
  const [shown, setShown] = useState<Record<string, string>>({});

  useEffect(() => {
    void useCredentialsStore.getState().loadRememberedArchives();
  }, []);

  // Opened near the bottom of the page, the form's buttons would be out of sight.
  const formRef = useRef<HTMLFormElement>(null);
  const formKey = editing ? (editing.key ?? "new") : null;
  useEffect(() => {
    if (formKey) formRef.current?.scrollIntoView({ block: "nearest" });
  }, [formKey]);

  const hide = (key: string) =>
    setShown((s) => Object.fromEntries(Object.entries(s).filter(([k]) => k !== key)));

  const startEditing = (next: Editing | null) => {
    setEditing(next);
    setReveal(false);
  };

  const toggleShown = async (key: string) => {
    if (key in shown) return hide(key);
    try {
      const password = await useCredentialsStore.getState().revealArchivePassword(key);
      setShown((s) => ({ ...s, [key]: password }));
    } catch (err) {
      toast.error(extractionError(err));
    }
  };

  /** Opens the entry's own row as a form, filled with what is saved. */
  const edit = async (entry: RememberedArchivePassword) => {
    let password = "";
    try {
      password = await useCredentialsStore.getState().revealArchivePassword(entry.key);
    } catch (err) {
      // Still editable: an empty password keeps whatever is stored.
      toast.error(extractionError(err));
    }
    startEditing({ key: entry.key, name: entry.name, password });
  };

  const canSave = editing !== null && !saving && (editing.key !== null || editing.password !== "");

  const save = async () => {
    if (!editing || !canSave) return;
    setSaving(true);
    try {
      await useCredentialsStore.getState().saveArchivePassword(editing.key, editing.name, editing.password);
      if (editing.key) hide(editing.key);
      startEditing(null);
    } catch (err) {
      toast.error(extractionError(err));
    } finally {
      setSaving(false);
    }
  };

  const remove = async (entry: RememberedArchivePassword) => {
    try {
      await useCredentialsStore.getState().forgetArchivePassword(entry.key);
      hide(entry.key);
      if (editing?.key === entry.key) startEditing(null);
      toast.success(t("archivePasswords.removed"));
    } catch (err) {
      toast.error(extractionError(err));
    }
  };

  const label = (entry: RememberedArchivePassword) => entry.name || t("archivePasswords.unnamed");
  const revealLabel = (on: boolean) => (on ? t("archivePasswords.hide") : t("archivePasswords.show"));

  const form = editing && (
    <form
      ref={formRef}
      className="space-y-3 rounded-lg border bg-muted/30 p-3"
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <div className="grid grid-cols-2 gap-3">
        <div className="space-y-1.5">
          <Label htmlFor="archivePwName" className="text-xs">{t("archivePasswords.name")}</Label>
          <Input
            id="archivePwName"
            className="h-8 text-sm"
            placeholder={t("archivePasswords.namePlaceholder")}
            value={editing.name}
            onChange={(e) => setEditing({ ...editing, name: e.target.value })}
          />
        </div>
        <div className="space-y-1.5">
          <Label htmlFor="archivePwValue" className="text-xs">{t("archivePasswords.password")}</Label>
          <div className="relative">
            <Input
              id="archivePwValue"
              type={reveal ? "text" : "password"}
              autoFocus
              autoComplete="new-password"
              spellCheck={false}
              className="h-8 pe-8 text-sm"
              placeholder={editing.key ? t("archivePasswords.keep") : undefined}
              value={editing.password}
              onChange={(e) => setEditing({ ...editing, password: e.target.value })}
            />
            <button
              type="button"
              aria-label={revealLabel(reveal)}
              onClick={() => setReveal((r) => !r)}
              className="absolute end-2 top-1/2 -translate-y-1/2 text-muted-foreground hover:text-foreground"
            >
              {reveal ? <EyeOff className="h-3.5 w-3.5" /> : <Eye className="h-3.5 w-3.5" />}
            </button>
          </div>
        </div>
      </div>
      <div className="flex justify-end gap-2">
        <Button type="button" variant="outline" size="sm" onClick={() => startEditing(null)}>
          {t("common.cancel")}
        </Button>
        <Button type="submit" size="sm" disabled={!canSave}>{t("common.save")}</Button>
      </div>
    </form>
  );

  return (
    <div className="space-y-3">
      <div className="flex items-start justify-between gap-3">
        <p className="text-xs text-muted-foreground">{t("archivePasswords.hint")}</p>
        <Button
          variant="outline"
          size="sm"
          className="shrink-0"
          disabled={secureStorage === false}
          onClick={() => startEditing({ key: null, name: "", password: "" })}
        >
          <Plus className="me-1 h-4 w-4" />
          {t("archivePasswords.add")}
        </Button>
      </div>

      {secureStorage === false && (
        <p className="flex items-start gap-2 rounded-md border border-warning/30 bg-warning/5 px-3 py-2 text-xs text-warning">
          <AlertTriangle className="h-4 w-4 shrink-0" />
          {t("archivePasswords.noStore")}
        </p>
      )}

      {editing?.key === null && form}

      {entries.length === 0 ? (
        <p className="text-xs text-muted-foreground">{t("archivePasswords.empty")}</p>
      ) : (
        <ul className="space-y-1.5">
          {entries.map((entry) => {
            if (editing?.key === entry.key) return <li key={entry.key}>{form}</li>;
            const visible = entry.key in shown;
            return (
              <li key={entry.key} className="flex items-center gap-1 rounded-md border px-3 py-1.5">
                <div className="min-w-0 flex-1">
                  <p className="truncate text-sm" title={label(entry)}>{label(entry)}</p>
                  <p
                    className={`font-mono text-xs text-muted-foreground ${
                      visible ? "select-text whitespace-pre-wrap break-all" : ""
                    }`}
                  >
                    {visible ? shown[entry.key] : "••••••••"}
                  </p>
                </div>
                <Button
                  variant="ghost"
                  size="icon"
                  className="h-7 w-7"
                  aria-label={`${revealLabel(visible)}: ${label(entry)}`}
                  title={revealLabel(visible)}
                  onClick={() => void toggleShown(entry.key)}
                >
                  {visible ? <EyeOff className="h-3.5 w-3.5" /> : <Eye className="h-3.5 w-3.5" />}
                </Button>
                <Button
                  variant="ghost"
                  size="icon"
                  className="h-7 w-7"
                  aria-label={`${t("archivePasswords.edit")}: ${label(entry)}`}
                  title={t("archivePasswords.edit")}
                  onClick={() => void edit(entry)}
                >
                  <Pencil className="h-3.5 w-3.5" />
                </Button>
                <Button
                  variant="ghost"
                  size="icon"
                  className="h-7 w-7 text-destructive hover:text-destructive"
                  aria-label={`${t("common.delete")}: ${label(entry)}`}
                  title={t("common.delete")}
                  onClick={() => void remove(entry)}
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </Button>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}
