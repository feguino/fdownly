import { useTranslation } from "react-i18next";
import { ArrowDown, ArrowDownToLine, ArrowUp, ArrowUpDown, ArrowUpToLine } from "@/components/ui/icons";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { useReorder } from "@/hooks/useReorder";
import type { MoveOp } from "@/lib/manual-order";
import { MenuButton } from "./MenuButton";

const ACTIONS: { op: MoveOp; Icon: typeof ArrowUp; key: string; shortcut: string }[] = [
  { op: "top", Icon: ArrowUpToLine, key: "ordering.moveTop", shortcut: "Alt+Home" },
  { op: "up", Icon: ArrowUp, key: "ordering.moveUp", shortcut: "Alt+↑" },
  { op: "down", Icon: ArrowDown, key: "ordering.moveDown", shortcut: "Alt+↓" },
  { op: "bottom", Icon: ArrowDownToLine, key: "ordering.moveBottom", shortcut: "Alt+End" },
];


export function OrderControls() {
  const { t } = useTranslation();
  const { reason, move } = useReorder();

  return (
    <div className="flex items-center gap-0.5" role="group" aria-label={t("ordering.label")}>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <MenuButton chevron icon={ArrowUpDown} label={t("ordering.short.menu")} title={t("ordering.label")} />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start" className="max-w-72">
          {ACTIONS.map(({ op, Icon, key, shortcut }) => (
            <DropdownMenuItem key={op} disabled={reason !== null} onClick={() => void move(op)}>
              <Icon className="me-2 h-4 w-4" />
              {t(key)}
              <span className="ms-auto ps-6 text-xs text-muted-foreground">{shortcut}</span>
            </DropdownMenuItem>
          ))}
          {reason && <p className="px-2 py-1.5 text-xs text-muted-foreground">{reason}</p>}
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  );
}
