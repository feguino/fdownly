import { useEffect } from 'react';
import { usePopupStore } from './store';
import { Header } from './components/Header';
import { ConnectionStatus } from './components/ConnectionStatus';
import { SiteToggle } from './components/SiteToggle';
import { ActiveDownloads } from './components/ActiveDownloads';
import { AddWithApp } from './components/AddWithApp';
import { Footer } from './components/Footer';
import { Loader } from '@/components/icons';

export default function App() {
  const { init, isConnecting, settings } = usePopupStore();

  useEffect(() => {
    init();
    return () => {
      usePopupStore.getState().cleanup();
    };
  }, [init]);

  const isDark =
    settings?.theme === 'dark' ||
    (settings?.theme === 'system' && window.matchMedia('(prefers-color-scheme: dark)').matches);

  return (
    <div className={isDark ? 'dark' : ''}>
      <div className="popup-root flex flex-col bg-ground text-foreground">
        <Header />

        {isConnecting && !settings ? (
          <div className="flex h-40 items-center justify-center gap-2 text-sm text-muted-foreground">
            <Loader className="h-4 w-4 animate-spin" />
            Connecting to FDownly
          </div>
        ) : (
          <>
            <ConnectionStatus />
            <SiteToggle />
            <ActiveDownloads />
            <AddWithApp />
          </>
        )}

        <Footer />
      </div>
    </div>
  );
}
