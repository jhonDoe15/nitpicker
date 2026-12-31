import path from 'node:path';
import { type OxlintCommand, oxlintCommand, spawnJsonAsync } from '../oxlint-process.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { PROBE_TIMEOUT_MS } from '../../../../../shared/processes/deadlines.mts';
import { cachedValue } from '../../../../../shared/values/caching/cached-value.mts';

const NO_RULES_CONFIG = path.join(import.meta.dirname, 'no-rules.json');

const listings = new Map<string, Promise<unknown>>();

/**
 * The rules oxlint has without a plugin. They are the same for every package, so a process that lints several asks
 * once. A listing that failed is asked for again.
 */
export async function listNativeRules(env?: Environment): Promise<unknown> {
  const oxlint = oxlintCommand(env);
  const key = JSON.stringify(oxlint);
  try {
    return await cachedValue(listings, key, () => listedBy(oxlint, env));
  } catch (error) {
    listings.delete(key);
    throw error;
  }
}

/** A config is named so that oxlint looks for none of the project's. */
function listedBy({ command, prefix }: OxlintCommand, env?: Environment): Promise<unknown> {
  const listing = ['--rules', '--format', 'json', '--config', NO_RULES_CONFIG];
  return spawnJsonAsync([...prefix, ...listing, import.meta.filename], {
    command,
    cwd: import.meta.dirname,
    env,
    context: 'oxlint --rules',
    timeoutMs: PROBE_TIMEOUT_MS,
  });
}
