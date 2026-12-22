import type { ExtensionSettings } from '@/types';
import { storage } from 'wxt/storage';
import { matchesExclusion, siteRuleForUrl } from '@/lib/site-rules';

// Storage keys
const SETTINGS_KEY = 'local:settings';
/**
 * Access token from pairing with the desktop app. Kept apart from settings so
 * saving or resetting the options never touches it; `local:` storage stays
 * on this device and is not synced.
 */
const PAIRING_TOKEN_KEY = 'local:pairingToken';
/**
 * Set at install and cleared by any pairing: until then the background asks
 * the app for the token again at each browser start, in case the app was
 * installed after the extension. Forgetting or revoking never sets it again.
 */
const AUTO_PAIR_KEY = 'local:autoPairPending';

/**
 * Storage manager for extension settings using WXT storage API
 */
export const settingsStorage = {
  /**
   * Get all settings
   */
  async get(): Promise<ExtensionSettings> {
    const settings = await storage.getItem<ExtensionSettings>(SETTINGS_KEY);
    if (!settings) {
      // Return defaults
      const { DEFAULT_EXTENSION_SETTINGS } = await import('@/types');
      return { ...DEFAULT_EXTENSION_SETTINGS };
    }
    return settings;
  },

  /**
   * Save settings
   */
  async set(settings: ExtensionSettings): Promise<void> {
    await storage.setItem(SETTINGS_KEY, settings);
  },

  /**
   * Update partial settings
   */
  async update(partial: Partial<ExtensionSettings>): Promise<ExtensionSettings> {
    const current = await this.get();
    const updated = { ...current, ...partial };
    await this.set(updated);
    return updated;
  },

  /**
   * Watch for setting changes
   */
  watch(callback: (settings: ExtensionSettings | null) => void): () => void {
    return storage.watch<ExtensionSettings>(SETTINGS_KEY, (newValue) => {
      callback(newValue);
    });
  },
};

export const pairingStorage = {
  async get(): Promise<string | null> {
    return (await storage.getItem<string>(PAIRING_TOKEN_KEY)) ?? null;
  },

  async set(token: string): Promise<void> {
    await storage.setItem(PAIRING_TOKEN_KEY, token);
    await storage.removeItem(AUTO_PAIR_KEY);
  },

  async autoPairPending(): Promise<boolean> {
    return (await storage.getItem<boolean>(AUTO_PAIR_KEY)) ?? false;
  },

  async setAutoPairPending(): Promise<void> {
    await storage.setItem(AUTO_PAIR_KEY, true);
  },

  async clear(): Promise<void> {
    await storage.removeItem(PAIRING_TOKEN_KEY);
  },

  watch(callback: (token: string | null) => void): () => void {
    return storage.watch<string>(PAIRING_TOKEN_KEY, (newValue) => callback(newValue ?? null));
  },
};

/**
 * Site exclusions. Rules use the syntax in lib/site-rules.ts; everything that
 * asks "is this page excluded?" goes through matchesExclusion().
 */
export const disabledSitesStorage = {
  /** Is this page URL excluded? */
  async isDisabled(url: string): Promise<boolean> {
    const settings = await settingsStorage.get();
    return matchesExclusion(url, settings.disabledSites);
  },

  /** Exclude the page's exact host. */
  async disable(url: string): Promise<void> {
    const rule = siteRuleForUrl(url);
    if (!rule) return;
    const settings = await settingsStorage.get();
    if (!settings.disabledSites.includes(rule)) {
      settings.disabledSites.push(rule);
      await settingsStorage.set(settings);
    }
  },

  /** Remove every rule that excludes this page (exact, wildcard or path). */
  async enable(url: string): Promise<void> {
    const settings = await settingsStorage.get();
    settings.disabledSites = settings.disabledSites.filter((rule) => !matchesExclusion(url, [rule]));
    await settingsStorage.set(settings);
  },

  /** Toggle for the current page; returns whether it is now excluded. */
  async toggle(url: string): Promise<boolean> {
    if (await this.isDisabled(url)) {
      await this.enable(url);
      return false;
    }
    await this.disable(url);
    return true;
  },
};
