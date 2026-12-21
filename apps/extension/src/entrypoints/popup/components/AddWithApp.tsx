import { useState } from 'react';
import { Clipboard, Link } from '@/components/icons';
import { Button, IconButton } from '@/components/ui';
import { t } from '@/lib/ui-text';
import { usePopupStore } from '../store';

/** Hands a link to the app's Add download window, where the user picks the queue and folder. */
export function AddWithApp() {
  const { isConnected } = usePopupStore();
  const [url, setUrl] = useState('');

  const add = () => {
    const link = url.trim();
    window.location.href = link
      ? `fdownly://add-download?url=${encodeURIComponent(link)}`
      : 'fdownly://add-download';
  };

  const paste = async () => {
    try {
      const text = (await navigator.clipboard.readText()).trim();
      if (text.startsWith('http://') || text.startsWith('https://')) setUrl(text);
    } catch (err) {
      console.error('Failed to read clipboard:', err);
    }
  };

  return (
    <form
      className="flex items-center gap-2 border-t bg-background px-3 py-3"
      onSubmit={(e) => {
        e.preventDefault();
        add();
      }}
    >
      <div className="relative min-w-0 flex-1">
        <Link className="pointer-events-none absolute start-2.5 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
        <input
          type="url"
          value={url}
          onChange={(e) => setUrl(e.target.value)}
          placeholder={t('popup.pasteHint')}
          aria-label={t('popup.linkLabel')}
          className="flex h-9 w-full min-w-0 rounded-md border border-input bg-background pe-9 ps-8 text-sm placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-50"
        />
        <IconButton
          icon={Clipboard}
          label={t('popup.paste')}
          bordered={false}
          onClick={() => void paste()}
          className="absolute end-0.5 top-1/2 h-8 w-8 -translate-y-1/2 text-muted-foreground"
        />
      </div>
      <Button type="submit" disabled={!isConnected} title={isConnected ? undefined : t('popup.startFirst')}>
        {t('popup.add')}
      </Button>
    </form>
  );
}
