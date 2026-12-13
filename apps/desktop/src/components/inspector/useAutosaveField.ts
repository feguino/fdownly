import { useEffect, useRef, useState } from "react";

export type SaveState = { kind: "idle" } | { kind: "saving" } | { kind: "saved" } | { kind: "error"; message: string };

/**
 * Text field that commits on Enter/blur and reverts on Escape (design.md §10.5).
 * While the user is editing, background refreshes of `value` never overwrite the draft.
 */
export function useAutosaveField(
  value: string,
  save: (next: string) => Promise<void>,
  onState: (s: SaveState) => void
) {
  const [draft, setDraft] = useState(value);
  const editing = useRef(false);

  useEffect(() => {
    if (!editing.current) setDraft(value);
  }, [value]);

  const commit = async () => {
    // Escape (or an unchanged field) ends editing; a later blur must not save.
    if (!editing.current) return;
    editing.current = false;
    if (draft === value) return;
    onState({ kind: "saving" });
    try {
      await save(draft);
      onState({ kind: "saved" });
    } catch (err) {
      // Keep the rejected value visible so the user can fix it.
      editing.current = true;
      onState({ kind: "error", message: String(err).replace(/^Error:\s*/, "") });
    }
  };

  return {
    value: draft,
    onChange: (e: React.ChangeEvent<HTMLInputElement>) => {
      editing.current = true;
      setDraft(e.target.value);
    },
    onBlur: () => void commit(),
    onKeyDown: (e: React.KeyboardEvent<HTMLInputElement>) => {
      if (e.key === "Enter") {
        e.preventDefault();
        void commit();
      } else if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        editing.current = false;
        setDraft(value);
        onState({ kind: "idle" });
      }
    },
  };
}
