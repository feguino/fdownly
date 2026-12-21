import { usePopupStore } from '../store';
import { t } from '@/lib/ui-text';
import { Settings2 } from '@/components/icons';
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
          {t(enabled ? 'popup.on' : 'popup.off')}
          <Switch
            checked={enabled}
            onCheckedChange={() => void toggleEnabled()}
            disabled={!settings}
            aria-label={t('options.enabled')}
          />
        </label>
        <IconButton
          icon={Settings2}
          label={t('popup.settings')}
          bordered={false}
          onClick={() => browser.runtime.openOptionsPage()}
        />
      </div>
    </header>
  );
}
