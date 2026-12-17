/** Share one scan and repeat only when another request arrived during the read.
 * Discard stale snapshots, including errors superseded by a newer request.
 */
export function archiveRefresh<T>(read: () => Promise<T>, publish: (value: T) => void, busy: (value: boolean) => void) {
  let running: Promise<void> | undefined;
  let dirty = false;

  async function drain() {
    try {
      busy(true);
      do {
        dirty = false;
        let value: T;
        try {
          // eslint-disable-next-line no-await-in-loop -- A trailing scan must start after the previous read.
          value = await read();
        } catch (error) {
          if (dirty) continue;
          throw error;
        }
        if (!dirty) publish(value);
      } while (dirty);
    } finally {
      running = undefined;
      busy(false);
    }
  }

  return () => {
    if (running) dirty = true;
    else running = Promise.resolve().then(drain);
    return running;
  };
}
