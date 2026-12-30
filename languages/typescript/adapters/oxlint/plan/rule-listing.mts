import { oxlintBinary, spawnJsonAsync } from '../oxlint-process.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { PROBE_TIMEOUT_MS } from '../../../../../shared/processes/deadlines.mts';

/** The rules oxlint has without a plugin. */
export async function listNativeRules(env?: Environment): Promise<unknown> {
  return spawnJsonAsync([oxlintBinary(), '--rules', '--format', 'json', import.meta.filename], {
    cwd: import.meta.dirname,
    env,
    context: 'oxlint --rules',
    timeoutMs: PROBE_TIMEOUT_MS,
  });
}
