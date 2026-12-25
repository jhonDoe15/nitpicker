import { ownerName } from '../call-views.mts';
import type { CallView } from '../views/call-shapes.mts';

const SUPABASE_SETUP = new Set([
  'removeChannel',
  'removeAllChannels',
  'getSession',
  'startAutoRefresh',
  'stopAutoRefresh',
]);
const OCTOKIT_SETUP = new Set(['auth', 'getInstallationOctokit']);
const SETUP_CALLS = new Map([
  ['@supabase/supabase-js', SUPABASE_SETUP],
  ['octokit', OCTOKIT_SETUP],
  ['@octokit/core', OCTOKIT_SETUP],
  ['@octokit/rest', OCTOKIT_SETUP],
]);

export function isClientSetup(pkg: string, view: CallView): boolean {
  const { method } = view;
  const calls = SETUP_CALLS.get(pkg);
  const logs = calls === OCTOKIT_SETUP && ownerName(view) === 'log';
  return logs || (method !== undefined && calls?.has(method) === true);
}
