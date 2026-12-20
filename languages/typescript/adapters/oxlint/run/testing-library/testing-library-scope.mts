import { fieldOf } from '../../../../../../shared/values/readers.mts';
import type { PlanGroup } from '../../plan/oxlint-shapes.mts';

const TESTING_LIBRARY_PREFIX = 'testing-library/';
export const UTILS_MODULE_SETTING = 'testing-library/utils-module';

export function isTestingLibraryRule(ruleId: string): boolean {
  return ruleId.startsWith(TESTING_LIBRARY_PREFIX);
}

function hasEngineSettings(group: PlanGroup): boolean {
  const settings = group.settings;
  const others = Object.keys(settings ?? {}).filter(
    (key) => key.startsWith(TESTING_LIBRARY_PREFIX) && key !== UTILS_MODULE_SETTING,
  );
  const value = fieldOf(group.settings, UTILS_MODULE_SETTING);
  return others.length === 0 && (value === undefined || typeof value === 'string');
}

export function testingLibraryOnEngine(groups: readonly PlanGroup[]): boolean {
  const testGroups = groups.filter((group) => Object.keys(group.rules).some(isTestingLibraryRule));
  return testGroups.length > 0 && testGroups.every(hasEngineSettings);
}
