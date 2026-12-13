/**
 * Expected-hash input. Mirrors
 * `Checksum::parse` in fdownly-types so the dialog can validate as the user
 * types; the backend parses again and has the last word.
 */
import type { ChecksumAlgorithm } from "@/types";

const BY_LENGTH: Record<number, ChecksumAlgorithm> = { 64: "sha256", 40: "sha1", 32: "md5" };
const LENGTH: Record<ChecksumAlgorithm, number> = { sha256: 64, sha1: 40, md5: 32 };

export const ALGORITHM_LABEL: Record<ChecksumAlgorithm, string> = {
  sha256: "SHA-256",
  sha1: "SHA-1",
  md5: "MD5",
};

function algorithmFromName(name: string): ChecksumAlgorithm | null {
  const n = name.trim().toLowerCase().replace(/[-_]/g, "");
  return n === "sha256" || n === "sha1" || n === "md5" ? n : null;
}

export type ParsedChecksum =
  | { ok: true; algorithm: ChecksumAlgorithm; hex: string }
  | { ok: false; reason: "not_hex" | "length" };

/** `hex`, `sha256:hex`, `SHA-256 hex` or `hex  filename`. */
export function parseChecksum(text: string): ParsedChecksum {
  const trimmed = text.trim();
  let named: ChecksumAlgorithm | null = null;
  let rest = trimmed;
  const sep = trimmed.search(/[:\s=]/);
  if (sep > 0) {
    const name = algorithmFromName(trimmed.slice(0, sep));
    if (name) {
      named = name;
      rest = trimmed.slice(sep + 1).trim();
    }
  }
  const hex = (rest.split(/\s+/)[0] ?? "").toLowerCase();
  if (!hex || !/^[0-9a-f]+$/.test(hex)) return { ok: false, reason: "not_hex" };
  const algorithm = named ?? BY_LENGTH[hex.length];
  if (!algorithm || LENGTH[algorithm] !== hex.length) return { ok: false, reason: "length" };
  return { ok: true, algorithm, hex };
}
