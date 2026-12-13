import { create } from "zustand";
import type { SiteCredential, CredentialRequest } from "@/types";

export interface RememberedArchivePassword {
  key: string;
  name: string;
}

// Browser preview only: stands in for the OS credential store, for the page session.
const previewPasswords = new Map<string, string>();

interface CredentialsState {
  // All saved credentials (passwords are never sent here: always "")
  credentials: SiteCredential[];
  /** Whether the OS credential store works (null = not known yet). */
  secureStorage: boolean | null;
  /** Archive passwords kept in the OS credential store (names only). */
  rememberedArchives: RememberedArchivePassword[];
  loadRememberedArchives: () => Promise<void>;
  forgetArchivePassword: (key: string) => Promise<void>;
  /** Add (no key) or edit a saved archive password; an empty one on edit keeps it. */
  saveArchivePassword: (key: string | null, name: string, password: string) => Promise<void>;
  /** Clear text, only when the user asks to see it. Never kept in this store. */
  revealArchivePassword: (key: string) => Promise<string>;
  // Whether credentials have been loaded from backend
  loaded: boolean;
  // Pending credential request (from 401/403 response)
  pendingRequest: CredentialRequest | null;

  // Actions
  loadFromBackend: () => Promise<void>;
  addCredential: (credential: SiteCredential) => Promise<SiteCredential>;
  updateCredential: (credential: SiteCredential) => Promise<SiteCredential>;
  deleteCredential: (id: string) => Promise<void>;
  // Handle credential request from download engine
  setPendingRequest: (request: CredentialRequest | null) => void;
}

export const useCredentialsStore = create<CredentialsState>()(
  (set) => ({
    credentials: [],
    secureStorage: null,
    rememberedArchives: [],
    loaded: false,
    pendingRequest: null,

    loadFromBackend: async () => {
      const isTauri = typeof window !== "undefined" && (window as any).__TAURI_INTERNALS__ !== undefined;
      if (!isTauri) {
        set({ loaded: true });
        return;
      }

      try {
        const { invoke } = await import("@tauri-apps/api/core");
        const [credentials, secureStorage] = await Promise.all([
          invoke<SiteCredential[]>("get_credentials"),
          invoke<boolean>("secret_store_available").catch(() => null),
        ]);
        set({ credentials, secureStorage, loaded: true });
      } catch (err) {
        console.error("[Credentials] Failed to load credentials from backend:", err);
        set({ loaded: true });
      }
    },

    addCredential: async (credential) => {
      const isTauri = typeof window !== "undefined" && (window as any).__TAURI_INTERNALS__ !== undefined;
      if (!isTauri) {
        throw new Error("Not in Tauri context");
      }

      const { invoke } = await import("@tauri-apps/api/core");
      const saved = await invoke<SiteCredential>("add_credential", { credential });
      set((state) => ({
        credentials: [...state.credentials, saved],
      }));
      return saved;
    },

    updateCredential: async (credential) => {
      const isTauri = typeof window !== "undefined" && (window as any).__TAURI_INTERNALS__ !== undefined;
      if (!isTauri) {
        throw new Error("Not in Tauri context");
      }

      const { invoke } = await import("@tauri-apps/api/core");
      const saved = await invoke<SiteCredential>("update_credential", { credential });
      set((state) => ({
        credentials: state.credentials.map((c) =>
          c.id === saved.id ? saved : c
        ),
      }));
      return saved;
    },

    deleteCredential: async (id) => {
      const isTauri = typeof window !== "undefined" && (window as any).__TAURI_INTERNALS__ !== undefined;
      if (!isTauri) {
        throw new Error("Not in Tauri context");
      }

      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("delete_credential", { id });
      set((state) => ({
        credentials: state.credentials.filter((c) => c.id !== id),
      }));
    },

    loadRememberedArchives: async () => {
      const isTauri = typeof window !== "undefined" && (window as any).__TAURI_INTERNALS__ !== undefined;
      if (!isTauri) return;
      const { invoke } = await import("@tauri-apps/api/core");
      try {
        set({ rememberedArchives: await invoke<RememberedArchivePassword[]>("get_remembered_archive_passwords") });
      } catch (err) {
        console.error("[Credentials] Failed to load remembered archive passwords:", err);
      }
    },

    saveArchivePassword: async (key, name, password) => {
      const isTauri = typeof window !== "undefined" && (window as any).__TAURI_INTERNALS__ !== undefined;
      let saved: string;
      if (isTauri) {
        const { invoke } = await import("@tauri-apps/api/core");
        saved = await invoke<string>("save_archive_password", { archive_key: key, name, password: password || null });
      } else {
        saved = key ?? crypto.randomUUID();
        if (password) previewPasswords.set(saved, password);
      }
      const entry = { key: saved, name: name.trim() };
      set((state) => ({
        rememberedArchives: key
          ? state.rememberedArchives.map((a) => (a.key === key ? entry : a))
          : [...state.rememberedArchives, entry],
      }));
    },

    revealArchivePassword: async (key) => {
      const isTauri = typeof window !== "undefined" && (window as any).__TAURI_INTERNALS__ !== undefined;
      if (!isTauri) return previewPasswords.get(key) ?? "";
      const { invoke } = await import("@tauri-apps/api/core");
      return invoke<string>("reveal_archive_password", { archive_key: key });
    },

    forgetArchivePassword: async (key) => {
      const isTauri = typeof window !== "undefined" && (window as any).__TAURI_INTERNALS__ !== undefined;
      if (isTauri) {
        const { invoke } = await import("@tauri-apps/api/core");
        await invoke("forget_archive_password", { archive_key: key });
      }
      previewPasswords.delete(key);
      set((state) => ({ rememberedArchives: state.rememberedArchives.filter((a) => a.key !== key) }));
    },

    setPendingRequest: (request) => {
      set({ pendingRequest: request });
    },
  })
);

/**
 * Load credentials from backend SQLite on app startup.
 */
export async function loadCredentialsFromBackend(): Promise<void> {
  console.log("[Credentials] loadCredentialsFromBackend called");
  await useCredentialsStore.getState().loadFromBackend();
}
