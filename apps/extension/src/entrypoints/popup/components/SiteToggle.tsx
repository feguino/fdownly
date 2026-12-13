import { usePopupStore } from '../store';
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
          {currentHostname}
        </span>
        <span className="block text-[12.5px] text-muted-foreground">
          {isSiteDisabled ? 'Downloads here stay in the browser' : 'Downloads here go to FDownly'}
        </span>
      </span>
      <Switch
        checked={!isSiteDisabled}
        onCheckedChange={() => void toggleSite()}
        aria-label={`Send downloads from ${currentHostname} to FDownly`}
      />
    </label>
  );
}
