import type { ModuleInfo } from '../lib/client/bindings';

export function prerequisiteLine(module: ModuleInfo): string {
  if (!module.prerequisites.length) return 'No prerequisites';
  const missing = module.prerequisites.filter((p) => !p.met);
  // Labels read "A mail account"; inside the sentence the article is lower case.
  const needs = (missing.length ? missing : module.prerequisites)
    .map((p) => p.label.replace(/^A(n?) /, 'a$1 '))
    .join(', ');
  return `Needs ${needs}. ${missing.length ? 'Missing.' : 'Ready.'}`;
}

/** A module whose prerequisites are unmet cannot be turned on. */
export const blocked = (module: ModuleInfo) =>
  module.status.state === 'off' && module.prerequisites.some((p) => !p.met);

/** The module is waiting for an AI connection, which is set up on the AI page. */
export const needsAi = (module: ModuleInfo) =>
  module.prerequisites.some((p) => p.id === 'ai_connection' && !p.met);
