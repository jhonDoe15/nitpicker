import { languageEntry } from '../languages/language-table.mts';
import { resolveHeadPolicy } from '../../languages/typescript/preset/head-policy.mts';
import type { HeadPolicyFile } from '../../languages/typescript/preset/typed/head-policy-types.mts';
import type { NitpickerConfig as Config } from '../../shared/values/config-types.mts';

export function resolveProjectHeadPolicy(
  config: Config = {},
  projectRoot?: string,
  host = {},
): HeadPolicyFile {
  const policy = resolveHeadPolicy(config, projectRoot);
  const headFacts = languageEntry(config.preset)?.headFacts;
  return projectRoot === undefined || headFacts === undefined
    ? policy
    : { ...policy, ...headFacts(projectRoot, config, host) };
}
