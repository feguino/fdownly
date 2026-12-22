import { useEffect, useRef, useState } from "react";
import { create } from "zustand";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Pencil } from "@/components/ui/icons";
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
import { useDownloadStore } from "@/stores/downloads";
import { isTorrentFolder, renameDownload } from "@/lib/relocate-actions";

const useRenameDialog = create<{ id: string | null }>(() => ({ id: null }));

/** Open the dialog to rename a download's file (a multi-file torrent's folder). */
export function openRenameDialog(id: string) {
  useRenameDialog.setState({ id });
}

export function RenameDownloadDialog() {
  const { t } = useTranslation();
  const id = useRenameDialog((s) => s.id);
  const download = useDownloadStore((s) => (id ? s.downloads.get(id) : undefined));
  const [name, setName] = useState("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const isFolder = !!download && isTorrentFolder(download);

  useEffect(() => {
    if (!id) return;
    const d = useDownloadStore.getState().downloads.get(id);
    setName(d?.filename ?? "");
    setError(null);
    // Select the name without its extension, as file managers do.
    requestAnimationFrame(() => {
      const el = input.current;
      if (!el || !d) return;
      el.focus();
      const dot = d.filename.lastIndexOf(".");
      const end = isTorrentFolder(d) || dot <= 0 ? d.filename.length : dot;
      el.setSelectionRange(0, end);
    });
  }, [id]);

  const close = () => useRenameDialog.setState({ id: null });

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!download) return;
    const trimmed = name.trim();
    if (!trimmed) {
      setError(t("relocate.nameRequired"));
      return;
    }
    if (trimmed === download.filename) {
      close();
      return;
    }
    setSaving(true);
    try {
      await renameDownload(download, trimmed);
      toast.success(t(download.torrent?.seeding ? "relocate.renamedSharing" : "relocate.renamed", { name: trimmed }));
      close();
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog open={!!id} onOpenChange={(o) => !o && close()}>
      <DialogContent className="sm:max-w-md">
        <form onSubmit={submit}>
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2">
              <Pencil className="h-5 w-5" />
              {t(isFolder ? "relocate.renameFolderTitle" : "relocate.renameTitle")}
            </DialogTitle>
            <DialogDescription>
              {t(isFolder ? "relocate.renameTorrentHint" : "relocate.renameHint")}
            </DialogDescription>
          </DialogHeader>
          <div className="space-y-2 py-4">
            <Label htmlFor="rename-download">{t("relocate.newName")}</Label>
            <Input
              id="rename-download"
              ref={input}
              value={name}
              spellCheck={false}
              onChange={(e) => {
                setName(e.target.value);
                setError(null);
              }}
              aria-invalid={!!error}
              aria-describedby={error ? "rename-download-error" : undefined}
            />
            {error && (
              <p id="rename-download-error" className="text-xs text-destructive">
                {error}
              </p>
            )}
          </div>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={close}>
              {t("common.cancel")}
            </Button>
            <Button type="submit" disabled={saving}>
              {t("relocate.rename")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
