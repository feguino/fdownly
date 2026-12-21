import { usePopupStore } from '../store';
import { t } from '@/lib/ui-text';
import { AlertCircle, Link2, Loader2, type AppIcon } from '@/components/icons';
import { Button } from '@/components/ui';
import { cn } from '@/lib/utils';

/**
 * Shown only when something needs the user: the extension is off, it isn't
 * paired, or the app isn't running. A working connection shows in the status
 * bar instead.
 */
export function ConnectionStatus() {
  const { isConnected, isConnecting, isUnpaired, settings, retryConnection } = usePopupStore();

  if (!settings) return null;

  if (!settings.enabled) {
    return (
      <Notice
        icon={AlertCircle}
        tone="muted"
        title={t('popup.offTitle')}
        body={t('popup.offBody')}
      />
    );
  }

  if (isConnected) return null;

  if (isConnecting) {
    return <Notice icon={Loader2} spin tone="muted" title={t('popup.connecting')} />;
  }

  if (isUnpaired) {
    return (
      <Notice
        icon={Link2}
        tone="warning"
        title={t('popup.unpairedTitle')}
        body={t('popup.unpairedBody')}
        action={
          <Button variant="outline" className="h-8 px-3" onClick={() => browser.runtime.openOptionsPage()}>
            {t('popup.enterCode')}
          </Button>
        }
      />
    );
  }

  return (
    <Notice
      icon={AlertCircle}
      tone="danger"
      title={t('popup.notRunningTitle')}
      body={t('popup.notRunningBody')}
      action={
        <Button variant="outline" className="h-8 px-3" onClick={() => void retryConnection()}>
          {t('popup.retry')}
        </Button>
      }
    />
  );
}

function Notice({
  icon: Icon,
  tone,
  title,
  body,
  action,
  spin,
}: {
  icon: AppIcon;
  tone: 'muted' | 'warning' | 'danger';
  title: string;
  body?: string;
  action?: React.ReactNode;
  spin?: boolean;
}) {
  return (
    <div className="border-b bg-background px-4 py-3" role="status">
      <div className="flex items-start gap-3">
        <Icon
          className={cn(
            'mt-0.5 h-[18px] w-[18px] shrink-0',
            tone === 'warning' && 'text-warning',
            tone === 'danger' && 'text-destructive',
            tone === 'muted' && 'text-muted-foreground',
            spin && 'animate-spin',
          )}
        />
        <div className="min-w-0 flex-1">
          <p className="text-sm font-medium">{title}</p>
          {body && <p className="mt-0.5 text-[13px] leading-snug text-muted-foreground">{body}</p>}
        </div>
        {action}
      </div>
    </div>
  );
}
