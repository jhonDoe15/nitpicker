import path from 'node:path';
import { oxlintCommand, spawnJsonAsync } from '../oxlint-process.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { PROBE_TIMEOUT_MS } from '../../../../../shared/processes/deadlines.mts';

const NO_RULES_CONFIG = path.join(import.meta.dirname, 'no-rules.json');

/** The rules oxlint has without a plugin. A config is named so that oxlint looks for none of the project's. */
export async function listNativeRules(env?: Environment): Promise<unknown> {
  const { command, prefix } = oxlintCommand(env);
  const listing = ['--rules', '--format', 'json', '--config', NO_RULES_CONFIG];
  return spawnJsonAsync([...prefix, ...listing, import.meta.filename], {
    command,
    cwd: import.meta.dirname,
    env,
    context: 'oxlint --rules',
    timeoutMs: PROBE_TIMEOUT_MS,
  });
}
