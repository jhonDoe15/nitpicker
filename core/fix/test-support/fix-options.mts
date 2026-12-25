import type { FixOptions } from '../run-fix.mts';

type RequiredOptions = Pick<
  FixOptions,
  'repositoryRoot' | 'projectRoot' | 'executeFixCommand' | 'headPolicy' | 'config'
>;

export function fixOptions(input: RequiredOptions & Partial<FixOptions>): FixOptions {
  return {
    baseRef: 'base',
    scope: undefined,
    environment: {},
    spawnEnvironment: undefined,
    dryRun: false,
    selectedRules: undefined,
    allFiles: false,
    recipes: undefined,
    analyzeFixes: undefined,
    verifyMode: 'narrow',
    ...input,
  };
}
