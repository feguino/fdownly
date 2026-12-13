import { useEffect, useState } from "react";
import { create } from "zustand";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Folder } from "@/components/ui/icons";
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
import { usePackageStore } from "@/stores/packages";
import { useDownloadStore } from "@/stores/downloads";
import { useViewPreferences } from "@/stores/view-preferences";
import { suggestPackageName } from "@/components/downloads/detailed/package-commands";

const useCreatePackageDialog = create<{ open: boolean; memberIds: string[] }>(() => ({
  open: false,
  memberIds: [],
}));

/** Open the dialog to create a package, optionally from selected downloads. */
export function openCreatePackageDialog(memberIds: string[] = []) {
  useCreatePackageDialog.setState({ open: true, memberIds });
}

export function CreatePackageDialog() {
  const { t } = useTranslation();
  const { open, memberIds } = useCreatePackageDialog();
  const [name, setName] = useState("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    const downloads = useDownloadStore.getState().downloads;
    const names = memberIds.map((id) => downloads.get(id)?.filename).filter((n): n is string => !!n);
    setName(suggestPackageName(names));
    setError(null);
  }, [open, memberIds]);

  const close = () => useCreatePackageDialog.setState({ open: false, memberIds: [] });

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) {
      setError(t("packages.errors.nameRequired"));
      return;
    }
    setSaving(true);
    try {
      const prefs = useViewPreferences.getState();
      const pkg = await usePackageStore.getState().createPackage({
        name: name.trim(),
        create_subfolder: prefs.createPackageSubfolder,
      }, memberIds);
      usePackageStore.getState().setActivePackageId(pkg.id);
      useDownloadStore.getState().clearSelection();
      prefs.setInspectorOpen(true);
      prefs.setInspectorTab("package");
      toast.success(t("packages.toasts.created", { name: pkg.name }));
      close();
    } catch (err) {
      setError(String(err));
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
              <Folder className="h-5 w-5 text-warning" />
              {t("packages.createTitle")}
            </DialogTitle>
            <DialogDescription>
              {memberIds.length > 0
                ? t("packages.createFromSelection", { n: memberIds.length })
                : t("packages.createEmpty")}
            </DialogDescription>
          </DialogHeader>
          <div className="space-y-2 py-4">
            <Label htmlFor="package-name">{t("packages.fields.name")}</Label>
            <Input
              id="package-name"
              autoFocus
              value={name}
              onChange={(e) => {
                setName(e.target.value);
                setError(null);
              }}
              aria-invalid={!!error}
              aria-describedby={error ? "package-name-error" : undefined}
            />
            {error && (
              <p id="package-name-error" className="text-xs text-destructive">
                {error}
              </p>
            )}
            <p className="text-xs text-muted-foreground">{t("packages.noFilesMoved")}</p>
          </div>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={close}>
              {t("common.cancel")}
            </Button>
            <Button type="submit" disabled={saving}>
              {t("packages.create")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
