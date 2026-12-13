import { PanelLeftClose, PanelLeftOpen } from "@/components/ui/icons";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { useUIStore } from "@/stores/ui";

export function SidebarToggleButton() {
  const { t } = useTranslation();
  const sidebarCollapsed = useUIStore((s) => s.sidebarCollapsed);
  const toggleSidebar = useUIStore((s) => s.toggleSidebar);
  const label = t("appMenu.toggleSidebar");
  const Icon = sidebarCollapsed ? PanelLeftOpen : PanelLeftClose;

  return (
    <Button
      type="button"
      variant="outline"
      size="icon"
      className="h-7 w-7 shrink-0 text-muted-foreground"
      aria-label={label}
      title={label}
      aria-expanded={!sidebarCollapsed}
      aria-controls="workspace-sidebar"
      onClick={toggleSidebar}
    >
      <Icon className="h-3.5 w-3.5" aria-hidden="true" />
    </Button>
  );
}
