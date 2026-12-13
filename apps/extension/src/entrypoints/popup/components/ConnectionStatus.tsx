import { usePopupStore } from '../store';
import { CheckCircle2, XCircle, AlertCircle, RefreshCw, KeyRound } from 'lucide-react';

export function ConnectionStatus() {
  const { isConnected, isConnecting, isUnpaired, settings, refresh, retryConnection } = usePopupStore();

  if (!settings?.enabled) {
    return (
      <div className="px-4 py-2 bg-muted/50 border-b">
        <div className="flex items-center gap-2 text-muted-foreground">
          <AlertCircle className="w-4 h-4" />
          <span className="text-sm">Extension is disabled</span>
        </div>
      </div>
    );
  }

  if (isConnecting) {
    return (
      <div className="px-4 py-2 bg-amber-500/10 border-b border-amber-500/20">
        <div className="flex items-center gap-2 text-amber-600 dark:text-amber-400">
          <RefreshCw className="w-4 h-4 animate-spin" />
          <span className="text-sm">Connecting to FDownly...</span>
        </div>
      </div>
    );
  }

  if (isConnected) {
    return (
      <div className="px-4 py-2 bg-green-500/10 border-b border-green-500/20">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 text-green-600 dark:text-green-400">
            <CheckCircle2 className="w-4 h-4" />
            <span className="text-sm">Connected to FDownly</span>
          </div>
          <button
            onClick={refresh}
            className="p-1 hover:bg-green-500/20 rounded transition-colors"
            title="Refresh"
          >
            <RefreshCw className="w-4 h-4" />
          </button>
        </div>
      </div>
    );
  }

  if (isUnpaired) {
    return (
      <div className="px-4 py-2 bg-amber-500/10 border-b border-amber-500/20">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 text-amber-600 dark:text-amber-400">
            <KeyRound className="w-4 h-4" />
            <span className="text-sm">Not paired with FDownly</span>
          </div>
          <button
            onClick={() => browser.runtime.openOptionsPage()}
            className="text-xs px-2 py-1 bg-amber-500/20 hover:bg-amber-500/30 rounded transition-colors"
          >
            Pair
          </button>
        </div>
        <p className="text-xs text-muted-foreground mt-1">
          In FDownly, open Settings → Browser integration and click Pair browser.
        </p>
      </div>
    );
  }

  return (
    <div className="px-4 py-2 bg-destructive/10 border-b border-destructive/20">
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-2 text-destructive">
          <XCircle className="w-4 h-4" />
          <span className="text-sm">FDownly not running</span>
        </div>
        <button
          onClick={retryConnection}
          className="text-xs px-2 py-1 bg-destructive/20 hover:bg-destructive/30 rounded transition-colors"
        >
          Retry
        </button>
      </div>
      <p className="text-xs text-muted-foreground mt-1">
        Start FDownly to capture downloads
      </p>
    </div>
  );
}
