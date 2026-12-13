import { usePopupStore } from '../store';
import { Settings } from '@/components/icons';
import { IconButton, Switch } from '@/components/ui';

export function Header() {
  const { settings, toggleEnabled } = usePopupStore();
  const enabled = !!settings?.enabled;

  return (
    <header className="flex items-center gap-2.5 border-b bg-background px-4 py-3">
      <img src="/icon/32.png" alt="" className="h-7 w-7" />
      <h1 className="text-[15px] font-semibold tracking-tight">FDownly</h1>

      <div className="ms-auto flex items-center gap-3">
        <label className="flex cursor-pointer items-center gap-2 text-[13px] text-muted-foreground">
          {enabled ? 'On' : 'Off'}
          <Switch
            checked={enabled}
            onCheckedChange={() => void toggleEnabled()}
            disabled={!settings}
            aria-label="Send downloads to FDownly"
          />
        </label>
        <IconButton
          icon={Settings}
          label="Extension settings"
          bordered={false}
          onClick={() => browser.runtime.openOptionsPage()}
        />
      </div>
    </header>
  );
}
