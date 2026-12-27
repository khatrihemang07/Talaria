/**
 * How many senders waiting to be decided the user has seen, on this device: the line on Overview
 * shows while there are more. Seen less as fewer wait, so that one found later brings it back.
 */
const KEY = 'talaria.money.senders-seen';
let changes = $state(0);

export function seen(): number {
  void changes;
  try {
    return Number(localStorage.getItem(KEY) ?? 0);
  } catch {
    return 0;
  }
}

export function see(count: number) {
  try {
    localStorage.setItem(KEY, String(count));
  } catch {
    // Said again after a restart.
  }
  changes++;
}

/** Fewer wait than were seen. */
export function lower(count: number) {
  if (count < seen()) see(count);
}
