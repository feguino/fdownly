# Multi-mirror downloading (issue #23)

Design note. A download keeps one
destination, one set of segments and one part file per segment; mirrors are
other URLs that can supply those bytes.

## 1. Source identity

Byte ranges from two servers may only be combined in one file when we can
prove afterwards that the result is the file we wanted. Same name, same
length, same ETag or matching sampled bytes are not proof (ETags are not
comparable across hosts, and a CDN can serve an older build with the same
length).

So a download is **verified** when it has an expected checksum (entered by
the user, or from a Metalink file). Then:

- every compatible mirror may supply segments at the same time;
- the final hash decides: Verified, or Mismatch (never auto-extracted, as in
  Phase C).

A download without a checksum is **unverified**. Mirrors are then used for
**failover with a full restart** only: when the current source fails for
good, the parts are deleted and the whole file is downloaded again from the
next usable mirror. Bytes from two sources never meet in one file. The Mirrors
tab says so and suggests adding a checksum.

## 2. Mirror validation

A mirror is tested with a ranged `GET bytes=0-0` (HEAD alone is not enough),
`Accept-Encoding: identity`, without the primary's credentials (section 5).

| Result | State | Use |
|---|---|---|
| 206 with `Content-Range: bytes 0-0/N`, N = the download's size | Compatible | segments (verified) or failover |
| 200 (ranges ignored), length = size or unknown | No ranges | failover with restart only |
| Size differs from the download's | Incompatible | never |
| 401/403/404/410, other 4xx | Failed | never, until tested again |
| Network error, 5xx, 429 | Unreachable | tested again on the next start |

Mirrors are tested when the download starts and on "Test" in the Mirrors tab.
During the download, a mirror whose response breaks the rules above
(range not honored, `Content-Range` total changed, `If-Range` mismatch) is
marked Incompatible and its segments go back to the queue.

## 3. Scheduler (verified downloads)

Pull-based, which adapts to throughput without a model:

1. The file is split into pieces: about `segments × sources × 2` of them,
   between 1 MiB and 32 MiB each, at most 128. Only when nothing has been
   downloaded yet; a resumed download keeps its segments.
2. Each usable source gets up to `max_connections` runners (default: the
   download's segment count). A runner takes the next unfinished segment from
   the shared queue and downloads it from its source. Faster sources finish
   sooner and take more segments.
3. On error the segment goes back to the queue with what it already wrote
   (its part file is source-agnostic: the bytes are checked by the final
   hash). The source:
   - retryable error: waits (Retry-After or backoff with jitter),
     then continues; after `max_retries` failures in a row it is Failed;
   - incompatible response or 4xx: out for this run.
4. When no source is left and segments remain, the download fails with the
   last error; the parts are kept for a later resume.

Strategies (per download):

- **Adaptive** (default): all usable sources at once, as above.
- **Failover**: only the primary URL; mirrors (by priority) join when it is
  out. Downloaded bytes are kept when the download is verified.

Not in this phase: Fastest, Balanced and Manual strategies; splitting a
running segment so an idle fast source can help with the tail ("end game").
Smaller pieces keep the tail short instead.

Global and per-server connection caps (`ConnectionLimiter`) apply to
every runner, so two mirrors on the same host share that host's cap.

## 4. Storage

Additive, backward compatible:

```sql
CREATE TABLE download_mirrors (
  id TEXT PRIMARY KEY,
  download_id TEXT NOT NULL,
  url TEXT NOT NULL,
  enabled INTEGER NOT NULL DEFAULT 1,
  priority INTEGER NOT NULL DEFAULT 0,   -- lower = tried first
  max_connections INTEGER,               -- NULL = the download's segment count
  validation TEXT NOT NULL,              -- pending | compatible | no_ranges | incompatible | failed | unreachable
  size INTEGER, last_error TEXT, checked_at TEXT, created_at TEXT NOT NULL
);
-- downloads.mirror_strategy TEXT (NULL = adaptive)
-- downloads.active_source TEXT   (unverified failover: the mirror id now in use)
```

`upsert_download` never writes these columns, like `checksum` and the
validators. Segments are unchanged; which source wrote a segment is not
stored, because for a verified download it does not matter and an unverified
one has a single source at a time (`active_source`).

Live numbers (speed, open connections, segments finished per source) are not
stored. While a mirrored download runs, the task emits
`MirrorActivity { download_id, sources }` about once a second.

## 5. Credentials

- Saved HTTP Basic credentials and browser cookies go only to the origin of
  the primary URL (same scheme, host and port), never to a mirror on another
  origin, including its validation request. reqwest already drops
  `Authorization` and `Cookie` on redirects to another host.
- A mirror on the primary's origin gets them (same server, same session).
- Mirror URLs are shown with their query string hidden (signed URLs carry
  tokens), as in the Download tab; "Copy URL" copies the full URL.

## 6. Metalink (DL-019)

Import `.meta4` (RFC 5854) and Metalink 3 (`.metalink`) files:

- one download per `<file>`; its name is sanitized and must not contain a path;
- `<size>` becomes the expected size; the strongest of sha-256, sha-1, md5
  becomes the checksum (so the download is verified);
- `<url>` elements (http/https only), ordered by `priority` (meta4) or
  `preference` (v3): the first is the primary, the rest are mirrors;
- `<metaurl>` (torrents), piece hashes and signatures are ignored.

Imported from Add → Import Metalink…, into the chosen folder and queue.

## 7. Tests

The test server runs several instances (one per mirror) in engine
tests:

- two verified mirrors and the primary all serve segments; the file is exact;
- a mirror that ignores ranges, or serves a different length, is never used
  for segments;
- a mirror that dies mid-way: its segments finish on the others;
- unverified: primary fails for good, the download restarts on the mirror
  and the result contains only the mirror's bytes;
- credentials and cookies are not sent to a mirror on another host;
- Metalink parsing: v3 and v4 samples, unsafe names, non-http URLs.
