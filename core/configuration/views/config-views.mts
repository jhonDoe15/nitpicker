import { DESCRIPTORS } from '../../languages/descriptors.mts';
import { listNames as untypedListNames } from '../../../shared/messages/messages.mts';
import { factRuleSettings as untypedFactRuleSettings } from '../../../shared/project-rules/fact-rules.mts';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';

export const listNames: (names: readonly string[]) => string = untypedListNames;

export const rejectMissingConfiguredBuild: (config: NitpickerConfig, projectRoot: string) => void =
  DESCRIPTORS.java.settings.rejectMissingConfiguredBuild;

export { isPlainObject } from '../../../shared/values/readers.mts';

export const factRuleSettings: (preset: string) => string[] = untypedFactRuleSettings;
