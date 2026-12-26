import type { ModuleInfo } from '../lib/client/bindings';

export function prerequisiteLine(module: ModuleInfo): string {
  if (!module.prerequisites.length) return 'No prerequisites';
  const missing = module.prerequisites.filter((p) => !p.met);
  const needs = (missing.length ? missing : module.prerequisites).map((p) => p.label).join(', ');
  return `Needs ${needs}. ${missing.length ? 'Missing.' : 'Ready.'}`;
}

/** A module whose prerequisites are unmet cannot be turned on. */
export const blocked = (module: ModuleInfo) =>
  module.status.state === 'off' && module.prerequisites.some((p) => !p.met);
