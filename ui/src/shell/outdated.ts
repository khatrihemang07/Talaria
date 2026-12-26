/** Who has to update when this device and the Mac no longer speak the same contract. */
const parts = (version: string) => version.split('.').map((n) => Number.parseInt(n, 10) || 0);

/** Positive when `a` is the newer version. */
export function compareVersions(a: string, b: string): number {
  const [left, right] = [parts(a), parts(b)];
  for (let i = 0; i < Math.max(left.length, right.length); i++) {
    const by = (left[i] ?? 0) - (right[i] ?? 0);
    if (by) return by;
  }
  return 0;
}

export function updateLine(mac: string, own: string, noun: string, what: string): string {
  const by = compareVersions(mac, own);
  if (by > 0) return `Update Talaria on this ${noun} to use ${what}.`;
  if (by < 0) return `Update Talaria on your Mac to use ${what}.`;
  return `The two versions of Talaria differ. Update the older one to use ${what}.`;
}
