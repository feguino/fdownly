import { useEffect, useState } from "react";
import { create } from "zustand";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Eye, EyeOff, KeyRound } from "@/components/ui/icons";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { useExtractionStore, extractionError } from "@/stores/extraction";
import { useCredentialsStore } from "@/stores/credentials";
import { useViewPreferences } from "@/stores/view-preferences";

interface Target {
  key: string;
  name: string;
  /** Why the app is asking; null when the user opened the dialog. */
  error: string | null;
}

/** Only the target archives are kept here; the password lives in component state until submitted. */
const usePasswordDialog = create<Target & { open: boolean; waiting: Target[] }>(() => ({
  open: false,
  key: "",
  name: "",
  error: null,
  waiting: [],
}));

export function openArchivePasswordDialog(key: string, name: string) {
  usePasswordDialog.setState({ open: true, key, name, error: null });
}

/** Ask for the password an extraction needs; one dialog at a time. */
function promptFor(target: Target) {
  const current = usePasswordDialog.getState();
  if (!current.open || current.key === target.key) {
    usePasswordDialog.setState({ open: true, ...target });
  } else {
    usePasswordDialog.setState({ waiting: [...current.waiting.filter((w) => w.key !== target.key), target] });
  }
}

/** Archives often share a password: try the others again. They ask again if it does not fit. */
function retryWaiting(keys: string[]) {
  const { tasks, retry } = useExtractionStore.getState();
  for (const task of tasks.values()) {
    if (task.status === "needs_password" && keys.includes(task.archive_key)) {
      void retry(task.id).catch((err) => toast.error(extractionError(err)));
    }
  }
}

/**
 * Archive password entry (design.md §11.3). By default session-only: the
 * value goes to the backend's in-memory store. "Remember" (issue #4) keeps it
 * in the OS credential store instead of FDownly's files, and Settings → Packages
 * lists it. Opens by itself when an extraction stops because no saved password
 * fits, unless that is switched off there.
 */
export function ArchivePasswordDialog() {
  const { t } = useTranslation();
  const { open, key, name, error } = usePasswordDialog();
  const [password, setPassword] = useState("");
  const [reveal, setReveal] = useState(false);
  const [saving, setSaving] = useState(false);
  const [rememberChoice, setRemember] = useState<boolean>();
  const saveByDefault = useViewPreferences((s) => s.saveArchivePasswords);
  const secureStorage = useCredentialsStore((s) => s.secureStorage);

  const remember = secureStorage === true && (rememberChoice ?? saveByDefault);

  // Only tasks that stop now prompt, not ones already waiting at startup.
  useEffect(
    () =>
      useExtractionStore.subscribe((state, prev) => {
        if (state.tasks === prev.tasks || !useViewPreferences.getState().askArchivePassword) return;
        for (const task of state.tasks.values()) {
          const before = prev.tasks.get(task.id);
          if (task.status === "needs_password" && before && before.status !== "needs_password") {
            promptFor({ key: task.archive_key, name: task.name, error: task.error });
          }
        }
      }),
    []
  );

  const reset = () => {
    setPassword("");
    setReveal(false);
    setRemember(undefined);
  };

  // Cancelling covers every waiting archive; they stay listed in Unpack tasks.
  const close = () => {
    reset();
    usePasswordDialog.setState({ open: false, waiting: [] });
  };

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!password) return;
    setSaving(true);
    // Closed first: a wrong password may ask again before this call returns.
    const { waiting } = usePasswordDialog.getState();
    usePasswordDialog.setState({ open: false, waiting: [] });
    try {
      await useExtractionStore.getState().setPassword(key, password, remember);
      if (remember) void useCredentialsStore.getState().loadRememberedArchives();
      toast.success(t("extraction.password.saved", { name }));
      reset();
      retryWaiting(waiting.map((w) => w.key));
    } catch (err) {
      usePasswordDialog.setState({ open: true, key, name, error, waiting });
      toast.error(extractionError(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog open={open} onOpenChange={(o) => !o && close()}>
      <DialogContent className="sm:max-w-md">
        <form onSubmit={submit}>
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2">
              <KeyRound className="h-5 w-5" />
              {t("extraction.password.title")}
            </DialogTitle>
            <DialogDescription className="break-all">{name}</DialogDescription>
          </DialogHeader>
          <div className="space-y-2 py-4">
            {error && (
              <p role="alert" className="pb-1 text-sm text-warning">
                {error}
              </p>
            )}
            <Label htmlFor="archive-password">{t("extraction.password.label")}</Label>
            <div className="flex gap-2">
              <Input
                id="archive-password"
                type={reveal ? "text" : "password"}
                autoFocus
                autoComplete="off"
                spellCheck={false}
                value={password}
                onChange={(e) => setPassword(e.target.value)}
              />
              <Button
                type="button"
                variant="outline"
                size="icon"
                onClick={() => setReveal((r) => !r)}
                aria-label={reveal ? t("extraction.password.hide") : t("extraction.password.reveal")}
                aria-pressed={reveal}
                title={reveal ? t("extraction.password.hide") : t("extraction.password.reveal")}
              >
                {reveal ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
              </Button>
            </div>
            {secureStorage === true && (
              <div className="flex items-center gap-2 pt-2">
                <Switch id="archive-password-remember" checked={remember} onCheckedChange={setRemember} />
                <Label htmlFor="archive-password-remember" className="text-sm font-normal cursor-pointer">
                  {t("extraction.password.remember")}
                </Label>
              </div>
            )}
            <p className="text-xs text-muted-foreground">
              {remember ? t("extraction.password.rememberHint") : t("extraction.password.sessionOnly")}
            </p>
          </div>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={close}>
              {t("common.cancel")}
            </Button>
            <Button type="submit" disabled={saving || !password}>
              {t("extraction.password.submit")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
