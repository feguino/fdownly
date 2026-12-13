import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { COLORS, appColor } from "@/lib/app-colors";
import { cn } from "@/lib/utils";

/** Button that opens a small grid of colours. Used for queues and categories. */
export function ColorPicker({ value, onChange }: { value: string; onChange: (color: string) => void }) {
  const { t } = useTranslation();
  const current = value.toLowerCase();
  return (
    <Popover>
      <PopoverTrigger asChild>
        <Button variant="outline" className="w-full justify-start gap-2">
          <span className="h-4 w-4 rounded" style={{ backgroundColor: appColor(value) }} />
          {t("queueDialog.changeColor")}
        </Button>
      </PopoverTrigger>
      <PopoverContent align="start" className="w-auto p-2.5">
        {/* The first row is the app's own palette */}
        <div className="grid grid-cols-8 gap-1.5">
          {COLORS.map((c) => {
            const selected = c.toLowerCase() === current;
            return (
              <button
                key={c}
                type="button"
                className={cn(
                  "h-5 w-5 rounded outline-none transition-transform hover:scale-110 focus-visible:ring-2 focus-visible:ring-ring",
                  selected && "ring-2 ring-foreground ring-offset-1 ring-offset-popover"
                )}
                style={{ backgroundColor: appColor(c) }}
                onClick={() => onChange(c)}
                aria-label={c}
                aria-pressed={selected}
              />
            );
          })}
        </div>
      </PopoverContent>
    </Popover>
  );
}
