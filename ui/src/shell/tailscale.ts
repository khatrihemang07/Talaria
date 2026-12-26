/** Why browser access is not ready, and what to do: a heading and a sentence. */
import type { BrowserAccess } from '../lib/client/bindings';

export const PROBLEMS: Record<Exclude<BrowserAccess['state'], 'ready'>, [string, string]> = {
  off: [
    'Browser access is off',
    'Turn it on to use Talaria in a browser. Talaria then gets its own private address on your Tailscale network.',
  ],
  not_installed: [
    'Needs Tailscale',
    'Tailscale is not installed on this Mac. Install it here and on the other device, signed in to the same account.',
  ],
  signed_out: [
    'Needs Tailscale',
    'Tailscale is installed but signed out on this Mac. Open it and sign in.',
  ],
  no_certificates: [
    'Needs HTTPS certificates',
    'Tailscale is ready, but certificates are off for your network. Turn them on in Tailscale’s DNS settings.',
  ],
  port_in_use: [
    'Tailscale is already in use',
    'Something else is being served on the address Talaria would use. Stop it, then try again.',
  ],
  failed: ['Browser access could not start', 'Check that Tailscale is running, then try again.'],
};
