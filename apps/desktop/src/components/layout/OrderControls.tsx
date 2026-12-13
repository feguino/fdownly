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

const ACTIONS: { op: MoveOp; Icon: typeof ArrowUp; key: string; short: string; shortcut: string }[] = [
  { op: "top", Icon: ArrowUpToLine, key: "ordering.moveTop", short: "ordering.short.top", shortcut: "Alt+Home" },
  { op: "up", Icon: ArrowUp, key: "ordering.moveUp", short: "ordering.short.up", shortcut: "Alt+↑" },
  { op: "down", Icon: ArrowDown, key: "ordering.moveDown", short: "ordering.short.down", shortcut: "Alt+↓" },
  { op: "bottom", Icon: ArrowDownToLine, key: "ordering.moveBottom", short: "ordering.short.bottom", shortcut: "Alt+End" },
];

/**
 * Manual queue order (design.md §4.1, §9.1) as regular toolbar buttons. A
 * narrow window has no room for four, so they fold into one menu there.
 */
export function OrderControls() {
  const { t } = useTranslation();
  const { reason, move } = useReorder();

  return (
    <div className="flex items-center gap-0.5" role="group" aria-label={t("ordering.label")}>
      <div className="hidden items-center gap-0.5 min-[1120px]:flex">
        {ACTIONS.map(({ op, Icon, key, short, shortcut }) => (
          <MenuButton
            key={op}
            icon={Icon}
            label={t(short)}
            // aria-disabled keeps the button focusable so the reason tooltip stays reachable.
            aria-disabled={reason !== null}
            aria-label={t(key)}
            title={reason ? `${t(key)} — ${reason}` : `${t(key)} (${shortcut})`}
            onClick={() => reason === null && void move(op)}
            className="aria-disabled:hover:bg-transparent"
          />
        ))}
      </div>
      <div className="min-[1120px]:hidden">
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <MenuButton icon={ArrowUpDown} label={t("ordering.short.menu")} title={t("ordering.label")} />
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
    </div>
  );
}
