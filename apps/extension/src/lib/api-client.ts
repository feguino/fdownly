import type {
  ShowDialogRequest,
  ShowDialogResponse,
  ShowBatchDialogRequest,
  StatusResponse,
  Queue,
  Download,
} from '@/types';
import type { MediaDownloadRequest, MediaDownloadResponse } from '@/lib/media-types';
import { setAppLanguage } from '@/lib/language';
import { pairingStorage } from '@/lib/storage';

/** The app refused our token (never paired, or revoked in FDownly's Settings). */
export class UnauthorizedError extends Error {
  constructor() {
    super('unauthorized');
    this.name = 'UnauthorizedError';
  }
}

/** Matches the desktop server (browser_server.rs). */
const WS_PROTOCOL = 'dlman.v1';
const WS_TOKEN_PREFIX = 'dlman.token.';
/** App ↔ extension protocol: 2 = pairing token. The app shows a mismatch. */
const PROTOCOL_VERSION = 2;

function extensionVersion(): string {
  try {
    return browser.runtime.getManifest().version;
  } catch {
    return 'unknown';
  }
}

/** Whether the desktop app can be used right now. */
export type Readiness = 'ready' | 'not-running' | 'unpaired';

export interface PairResult {
  success: boolean;
  /** `wrong_code`, `no_active_code`, or a network error message. */
  error?: string;
}

// ============================================================================
// WebSocket event types — matches Rust WsEvent struct exactly
// ============================================================================

export interface WsEvent {
  type: string;
  id?: string;
  downloaded?: number;
  total?: number | null;
  speed?: number;
  eta?: number | null;
  status?: string;
  message?: string;
}

export type WsEventHandler = (event: WsEvent) => void;

export interface FDownlyClientOptions {
  port: number;
  onConnect?: () => void;
  onDisconnect?: () => void;
  onEvent?: WsEventHandler;
  onError?: (error: string) => void;
  /** A request was refused with 401: the stored token is missing or revoked. */
  onUnauthorized?: () => void;
}

// ============================================================================
// FDownly Client
//
// Architecture:
//   HTTP REST is the PRIMARY transport for all commands.
//   WebSocket is OPTIONAL — used only for receiving real-time events
//   (progress, status changes) from the desktop app.
//   All actual operations (add, pause, resume, cancel, query) go through HTTP.
// ============================================================================

export class FDownlyClient {
  private ws: WebSocket | null = null;
  private options: FDownlyClientOptions;
  private isConnecting = false;
  private keepaliveInterval: ReturnType<typeof setInterval> | null = null;
  private intentionalClose = false;

  constructor(options: FDownlyClientOptions) {
    this.options = options;
  }

  /** Change some options; the others stay. */
  configure(options: Partial<FDownlyClientOptions>): void {
    this.options = { ...this.options, ...options };
  }

  private get baseUrl(): string {
    return `http://localhost:${this.options.port}`;
  }

  private get wsUrl(): string {
    return `ws://localhost:${this.options.port}/ws`;
  }

  /**
   * Whether the WebSocket is currently open.
   * Note: HTTP calls work even when WS is down.
   */
  get isConnected(): boolean {
    return this.ws?.readyState === WebSocket.OPEN;
  }

  // ==========================================================================
  // WebSocket — event stream only
  // ==========================================================================

  /**
   * Open a WebSocket connection for real-time events.
   * Returns true if the WS connected successfully.
   */
  async connect(): Promise<boolean> {
    if (this.isConnecting || this.isConnected) {
      return this.isConnected;
    }

    // Browsers cannot set headers on a WebSocket, so the token travels as a
    // subprotocol. Without a token there is nothing to connect with.
    const token = await pairingStorage.get();
    if (!token) {
      return false;
    }

    this.isConnecting = true;
    this.intentionalClose = false;

    return new Promise<boolean>((resolve) => {
      try {
        this.ws = new WebSocket(this.wsUrl, [WS_PROTOCOL, `${WS_TOKEN_PREFIX}${token}`]);

        const timeout = setTimeout(() => {
          if (this.isConnecting) {
            this.isConnecting = false;
            this.ws?.close();
            resolve(false);
          }
        }, 3000);

        this.ws.onopen = () => {
          clearTimeout(timeout);
          console.log('[FDownly] WebSocket connected');
          this.isConnecting = false;
          this.startKeepalive();
          this.options.onConnect?.();
          resolve(true);
        };

        this.ws.onclose = () => {
          clearTimeout(timeout);
          console.log('[FDownly] WebSocket closed');
          this.isConnecting = false;
          this.stopKeepalive();
          this.ws = null;
          if (!this.intentionalClose) {
            this.options.onDisconnect?.();
          }
        };

        this.ws.onerror = () => {
          clearTimeout(timeout);
          this.isConnecting = false;
          resolve(false);
        };

        this.ws.onmessage = (event) => {
          try {
            const data = event.data as string;
            // Handle pong keepalive response
            if (data === '"pong"' || data === 'pong') {
              return;
            }
            const wsEvent: WsEvent = JSON.parse(data);
            this.handleWsEvent(wsEvent);
          } catch (error) {
            console.error('[FDownly] Failed to parse WS message:', error);
          }
        };
      } catch (error) {
        console.error('[FDownly] Failed to create WebSocket:', error);
        this.isConnecting = false;
        resolve(false);
      }
    });
  }

  /**
   * Gracefully close the WebSocket.
   */
  disconnect(): void {
    this.intentionalClose = true;
    this.stopKeepalive();
    if (this.ws) {
      this.ws.close();
      this.ws = null;
    }
  }

  /**
   * Send periodic pings to keep the connection alive and detect stale sockets.
   */
  private startKeepalive(): void {
    this.stopKeepalive();
    this.keepaliveInterval = setInterval(() => {
      if (this.ws?.readyState === WebSocket.OPEN) {
        try {
          this.ws.send('"ping"');
        } catch {
          // Socket dead — close will fire and trigger onDisconnect
          this.ws?.close();
        }
      }
    }, 25_000); // 25s — well within typical 30s idle timeouts
  }

  private stopKeepalive(): void {
    if (this.keepaliveInterval) {
      clearInterval(this.keepaliveInterval);
      this.keepaliveInterval = null;
    }
  }

  /**
   * Route incoming WS events to callbacks.
   */
  sendRenewedLink(request: string, url: string) {
    if (this.ws?.readyState === WebSocket.OPEN) this.ws.send(JSON.stringify({ request, url }));
  }

  private handleWsEvent(event: WsEvent): void {
    switch (event.type) {
      case 'progress':
        if (event.id) {
          this.options.onEvent?.(event);
        }
        break;
      case 'language':
        void setAppLanguage(event.message);
        break;
      case 'renew_link':
      case 'status_changed':
      case 'download_added':
        this.options.onEvent?.(event);
        break;
      case 'error':
        this.options.onError?.(event.message || 'Unknown error');
        break;
      default:
        // Forward any unknown event types too
        this.options.onEvent?.(event);
    }
  }

  // ==========================================================================
  // HTTP REST — primary transport for all operations
  // ==========================================================================

  private async httpRequest<T>(
    method: 'GET' | 'POST' | 'DELETE',
    path: string,
    body?: unknown,
    timeout = 10_000,
  ): Promise<T> {
    const token = await pairingStorage.get();
    if (!token) {
      throw new UnauthorizedError();
    }
    const response = await fetch(`${this.baseUrl}${path}`, {
      method,
      headers: {
        'Content-Type': 'application/json',
        Authorization: `Bearer ${token}`,
        // Shown in the app's Settings → Browser integration (issue #20).
        'X-DLMan-Extension': extensionVersion(),
        'X-DLMan-Protocol': String(PROTOCOL_VERSION),
      },
      body: body ? JSON.stringify(body) : undefined,
      signal: AbortSignal.timeout(timeout),
    });

    if (response.status === 401) {
      this.options.onUnauthorized?.();
      throw new UnauthorizedError();
    }
    if (!response.ok) {
      const text = await response.text();
      throw new Error(text || `HTTP ${response.status}`);
    }

    return response.json();
  }

  // ==========================================================================
  // Public API — all go through HTTP
  // ==========================================================================

  /**
   * Quick health check — is the desktop app running? Its answer also carries
   * the app's language, which the extension follows.
   */
  async ping(): Promise<boolean> {
    try {
      const response = await fetch(`${this.baseUrl}/ping`, {
        method: 'GET',
        signal: AbortSignal.timeout(2000),
      });
      if (response.ok) {
        // Older apps answer plain "pong".
        const answer = await response.json().catch(() => null) as { language?: string } | null;
        await setAppLanguage(answer?.language);
      }
      return response.ok;
    } catch {
      return false;
    }
  }

  /**
   * Is the app running, and do we hold a token for it? A revoked token is
   * found out on the next request (401 → onUnauthorized).
   */
  async ready(): Promise<Readiness> {
    if (!(await this.ping())) return 'not-running';
    return (await pairingStorage.get()) ? 'ready' : 'unpaired';
  }

  /**
   * Like ready(), but asks the app whether the token is still accepted.
   */
  async checkAccess(): Promise<Readiness> {
    if (!(await this.ping())) return 'not-running';
    try {
      await this.httpRequest<StatusResponse>('GET', '/api/status');
      return 'ready';
    } catch (error) {
      return error instanceof UnauthorizedError ? 'unpaired' : 'not-running';
    }
  }

  /**
   * Exchange the one-time code shown in FDownly → Settings for a token and
   * store it. Needs no token itself.
   */
  async pair(code: string): Promise<PairResult> {
    try {
      const response = await fetch(`${this.baseUrl}/pair`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ code }),
        signal: AbortSignal.timeout(10_000),
      });
      const result = (await response.json()) as { success: boolean; token?: string; error?: string };
      if (!result.success || !result.token) {
        return { success: false, error: result.error || `HTTP ${response.status}` };
      }
      await pairingStorage.set(result.token);
      return { success: true };
    } catch (error) {
      return { success: false, error: error instanceof Error ? error.message : 'Unknown error' };
    }
  }

  async getStatus(): Promise<StatusResponse | null> {
    try {
      return await this.httpRequest<StatusResponse>('GET', '/api/status');
    } catch {
      return null;
    }
  }

  async getQueues(): Promise<Queue[]> {
    try {
      return await this.httpRequest<Queue[]>('GET', '/api/queues');
    } catch (error) {
      console.error('[FDownly] Failed to get queues:', error);
      return [];
    }
  }

  async getDownloads(): Promise<Download[]> {
    try {
      return await this.httpRequest<Download[]>('GET', '/api/downloads');
    } catch (error) {
      console.error('[FDownly] Failed to get downloads:', error);
      return [];
    }
  }

  async addDownload(request: ShowDialogRequest): Promise<ShowDialogResponse> {
    return this.showDialog(request);
  }

  /**
   * Show the single download dialog in the desktop app.
   * Does NOT start the download — opens the dialog for user confirmation.
   */
  async showDialog(request: ShowDialogRequest): Promise<ShowDialogResponse> {
    try {
      return await this.httpRequest<ShowDialogResponse>('POST', '/api/show-dialog', request);
    } catch (error) {
      console.error('[FDownly] Failed to show dialog:', error);
      return {
        success: false,
        error: error instanceof Error ? error.message : 'Unknown error',
      };
    }
  }

  /**
   * Does the link give the app the file too, not a sign-in page? Only a clear
   * no counts: older apps cannot answer.
   */
  async canFetch(request: ShowDialogRequest): Promise<boolean> {
    try {
      const answer = await this.httpRequest<{ can_fetch?: boolean }>('POST', '/api/can-fetch', request);
      return answer.can_fetch !== false;
    } catch {
      return true;
    }
  }

  /**
   * Open the Add Torrent dialog in the desktop app for a magnet link.
   * Nothing downloads until the user confirms there.
   */
  async openTorrent(magnet: string): Promise<ShowDialogResponse> {
    try {
      return await this.httpRequest<ShowDialogResponse>('POST', '/api/torrent', { magnet });
    } catch (error) {
      console.error('[FDownly] Failed to open torrent:', error);
      return {
        success: false,
        error: error instanceof Error ? error.message : 'Unknown error',
      };
    }
  }

  /**
   * Show the batch download dialog in the desktop app.
   * Sends multiple URLs at once; app opens batch import dialog.
   */
  async showBatchDialog(request: ShowBatchDialogRequest): Promise<ShowDialogResponse> {
    try {
      return await this.httpRequest<ShowDialogResponse>('POST', '/api/show-dialog/batch', request);
    } catch (error) {
      console.error('[FDownly] Failed to show batch dialog:', error);
      return {
        success: false,
        error: error instanceof Error ? error.message : 'Unknown error',
      };
    }
  }

  async pauseDownload(id: string): Promise<{ success: boolean; error?: string }> {
    try {
      return await this.httpRequest<{ success: boolean; error?: string }>(
        'POST',
        `/api/downloads/${id}/pause`,
      );
    } catch (error) {
      return {
        success: false,
        error: error instanceof Error ? error.message : 'Unknown error',
      };
    }
  }

  async resumeDownload(id: string): Promise<{ success: boolean; error?: string }> {
    try {
      return await this.httpRequest<{ success: boolean; error?: string }>(
        'POST',
        `/api/downloads/${id}/resume`,
      );
    } catch (error) {
      return {
        success: false,
        error: error instanceof Error ? error.message : 'Unknown error',
      };
    }
  }

  async cancelDownload(id: string): Promise<{ success: boolean; error?: string }> {
    try {
      return await this.httpRequest<{ success: boolean; error?: string }>(
        'POST',
        `/api/downloads/${id}/cancel`,
      );
    } catch (error) {
      return {
        success: false,
        error: error instanceof Error ? error.message : 'Unknown error',
      };
    }
  }

  social(action: 'resolve' | 'download' | 'open', body: { url: string; format_id?: string; prefetch?: boolean }) {
    return this.httpRequest('POST', '/api/social/' + action, body, 120_000);
  }

  /**
   * Send a media download request to the desktop app.
   * For direct files, opens the download dialog.
   * For HLS/DASH, the core engine handles segment download and merge.
   */
  async downloadMedia(request: MediaDownloadRequest): Promise<MediaDownloadResponse> {
    try {
      return await this.httpRequest<MediaDownloadResponse>('POST', '/api/media/download', request);
    } catch (error) {
      console.error('[FDownly] Failed to send media download:', error);
      return {
        success: false,
        error: error instanceof Error ? error.message : 'Unknown error',
      };
    }
  }
}

// ============================================================================
// Singleton
// ============================================================================

let clientInstance: FDownlyClient | null = null;

/**
 * Get or create the singleton FDownly client.
 * Options are only used when creating the first instance.
 */
export function getFDownlyClient(options?: Partial<FDownlyClientOptions>): FDownlyClient {
  if (!clientInstance) {
    clientInstance = new FDownlyClient({
      port: options?.port || 7899,
      ...options,
    });
  } else if (options) {
    // Whoever asked first may not have had the callbacks.
    clientInstance.configure(options);
  }
  return clientInstance;
}

/**
 * Reset the client (used when port changes or for testing).
 */
export function resetFDownlyClient(): void {
  clientInstance?.disconnect();
  clientInstance = null;
}
