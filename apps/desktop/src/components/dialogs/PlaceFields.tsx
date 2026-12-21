import { open as openFolder } from "@tauri-apps/plugin-dialog";
import { toast } from "sonner";
import { useTranslation } from "react-i18next";
import { Folder } from "@/components/ui/icons";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { translateQueueName, useQueuesArray } from "@/stores/queues";

export const DEFAULT_QUEUE_ID = "00000000-0000-0000-0000-000000000000";

interface PlaceFieldsProps {
  /** Start of the fields' ids. */
  id: string;
  destination: string;
  onDestination: (path: string) => void;
  queueId: string;
  onQueue: (id: string) => void;
}

/** Where new downloads go: the folder and the queue. */
export function PlaceFields({ id, destination, onDestination, queueId, onQueue }: PlaceFieldsProps) {
  const { t, i18n } = useTranslation();
  const queues = useQueuesArray();
  const browse = async () => {
    try {
      const dir = await openFolder({ directory: true, multiple: false, defaultPath: destination || undefined });
      if (typeof dir === "string") onDestination(dir);
    } catch {
      toast.error(t("toasts.dirPickerFailed"));
    }
  };
  return (
    <>
      <div className="space-y-1.5">
        <Label htmlFor={`${id}-destination`} className="flex items-center gap-2 text-xs font-medium text-muted-foreground">
          <Folder className="h-3.5 w-3.5" />
          {t("newDownload.saveTo")}
        </Label>
        <div className="flex gap-2">
          <Input id={`${id}-destination`} value={destination} onChange={(e) => onDestination(e.target.value)} />
          <Button variant="outline" onClick={() => void browse()}>{t("newDownload.browse")}</Button>
        </div>
      </div>
      <div className="space-y-1.5">
        <Label id={`${id}-queue`} className="text-xs font-medium text-muted-foreground">{t("newDownload.queue")}</Label>
        <Select dir={i18n.dir()} value={queueId} onValueChange={onQueue}>
          <SelectTrigger aria-labelledby={`${id}-queue`}>
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {queues.map((q) => (
              <SelectItem key={q.id} value={q.id}>{translateQueueName(q.name)}</SelectItem>
            ))}
          </SelectContent>
        </Select>
      </div>
    </>
  );
}
