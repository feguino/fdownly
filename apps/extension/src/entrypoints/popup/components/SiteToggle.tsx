import { usePopupStore } from '../store';
import { t } from '@/lib/ui-text';
import { Globe } from '@/components/icons';
import { Switch } from '@/components/ui';

export function SiteToggle() {
  const { currentHostname, isSiteDisabled, toggleSite, settings } = usePopupStore();

  if (!settings?.enabled || !currentHostname) return null;

  return (
    <label className="flex cursor-pointer items-center gap-3 border-b bg-background px-4 py-2.5">
      <Globe className="h-[18px] w-[18px] shrink-0 text-muted-foreground" />
      <span className="min-w-0 flex-1">
        <span className="block truncate text-sm font-medium" title={currentHostname}>
          <bdi>{currentHostname}</bdi>
        </span>
        <span className="block text-[12.5px] text-muted-foreground">
          {isSiteDisabled ? t('popup.siteOff') : t('popup.siteOn')}
        </span>
      </span>
      <Switch
        checked={!isSiteDisabled}
        onCheckedChange={() => void toggleSite()}
        aria-label={t('popup.siteToggle', { site: currentHostname })}
      />
    </label>
  );
}
