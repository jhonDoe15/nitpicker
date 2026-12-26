import { languageEntry } from '../languages/language-table.mts';
import type { NitpickerConfig as Config } from '../../shared/values/config-types.mts';
import { typescriptRuntime } from '../languages/typescript-runtime.mts';

export function resolveProjectHeadPolicy(
  config: Config = {},
  projectRoot?: string,
  host = {},
): typescriptRuntime.HeadPolicyFile {
  const policy = typescriptRuntime.resolveHeadPolicy(config, projectRoot);
  const headFacts = languageEntry(config.preset)?.headFacts;
  return projectRoot === undefined || headFacts === undefined
    ? policy
    : { ...policy, ...headFacts(projectRoot, config, host) };
}
