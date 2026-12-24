import type { CallView } from '../call-views.mts';

const OCTOKIT_SETUP = new Set(['auth', 'getInstallationOctokit']);
const SETUP_CALLS = new Map([
  ['@supabase/supabase-js', new Set(['removeChannel', 'removeAllChannels'])],
  ['octokit', OCTOKIT_SETUP],
  ['@octokit/core', OCTOKIT_SETUP],
  ['@octokit/rest', OCTOKIT_SETUP],
]);

export function isClientSetup(pkg: string, { method }: CallView): boolean {
  return method !== undefined && SETUP_CALLS.get(pkg)?.has(method) === true;
}
