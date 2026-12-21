import { useState } from 'react';
import { usePopupStore } from '../store';
import { t } from '@/lib/ui-text';
import { Download, ExternalLink, Loader2 } from '@/components/icons';
import { formatSpeed } from '@/lib/utils';
import { cn } from '@/lib/utils';

/** A status bar like the app's: what is running and how fast, and a way into the app. */
export function Footer() {
  const { isConnected, activeDownloads } = usePopupStore();
  const [isOpening, setIsOpening] = useState(false);

  const downloading = activeDownloads.filter((d) => d.status === 'downloading');
  const speed = downloading.reduce((sum, d) => sum + (d.speed ?? 0), 0);

  const openFDownly = async () => {
    setIsOpening(true);
    try {
      const opened = await tryOpenProtocol('fdownly://open');
      if (!opened) {
        browser.notifications.create({
          type: 'basic',
          iconUrl: 'icon/128.png',
          title: t('popup.open'),
          message: t('popup.openHelp'),
        });
      }
    } finally {
      setIsOpening(false);
    }
  };

  return (
    <footer className="flex h-9 items-center gap-3 border-t bg-background px-4 text-[12.5px] text-muted-foreground">
      {isConnected ? (
        <>
          <span className="flex items-center gap-1.5">
            <Download className={cn('h-3.5 w-3.5', downloading.length > 0 && 'text-flow')} />
            {downloading.length === 0 ? t('popup.connected') : t('popup.active', { count: downloading.length })}
          </span>
          {speed > 0 && <span dir="ltr" className="tabular-nums text-foreground">{formatSpeed(speed)}</span>}
        </>
      ) : (
        <span>{t('popup.notConnected')}</span>
      )}

      <button
        type="button"
        onClick={() => void openFDownly()}
        disabled={isOpening}
        className="ms-auto flex items-center gap-1.5 rounded px-1 py-0.5 transition-colors hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-50"
      >
        {isOpening ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <ExternalLink className="h-3.5 w-3.5" />}
        {t('popup.open')}
      </button>
    </footer>
  );
}

/** Tries the fdownly:// link in a hidden frame; false if nothing handled it. */
function tryOpenProtocol(url: string): Promise<boolean> {
  return new Promise((resolve) => {
    const iframe = document.createElement('iframe');
    iframe.style.display = 'none';
    document.body.appendChild(iframe);

    let handled = false;
    const timeout = setTimeout(() => {
      if (!handled) {
        document.body.removeChild(iframe);
        resolve(false);
      }
    }, 500);

    try {
      iframe.contentWindow?.location.replace(url);
      setTimeout(() => {
        handled = true;
        clearTimeout(timeout);
        document.body.removeChild(iframe);
        resolve(true);
      }, 100);
    } catch {
      clearTimeout(timeout);
      document.body.removeChild(iframe);
      resolve(false);
    }
  });
}
