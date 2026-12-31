import { describe, expect, it } from 'vitest';
import type { Naming } from '../../plan/oxlint-shapes.mts';
import type { StageConfig } from '../../stage/oxlint-stage.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { lintConfigs } from '../stage-lint.mts';

const naming: Naming = {
  ruleNames: new Map(),
  messageIdOf: () => undefined,
  ruleMessages: {},
  neutralized: new Map(),
};
const stageFiles = {
  nativeConfigPath: 'n.json',
  files: ['a.ts'],
  loadsPlugins: false,
  ruleSets: new Map(),
};
const configs: StageConfig[] = [
  { ...stageFiles, configPath: 'plain.json', typeAware: false },
  { ...stageFiles, configPath: 'typed.json', typeAware: true },
];

async function collectorsWith(environment: Environment) {
  const collectors: Record<string, string | undefined> = {};
  await lintConfigs({
    stage: '.',
    naming,
    environment,
    timeoutMs: undefined,
    unfilteredKeys: true,
    configs,
    spawnReport: (command, { env }) => {
      collectors[command.includes('--type-aware') ? 'typed' : 'plain'] = env?.['GOGC'];
      return Promise.resolve({ diagnostics: [] });
    },
  });
  return collectors;
}

describe('the environment of the passes', () => {
  it('turns the Go collector off for the type-aware pass only', async () => {
    expect(await collectorsWith({})).toEqual({ plain: undefined, typed: 'off' });
  });

  it("keeps the user's collector setting", async () => {
    expect(await collectorsWith({ GOGC: '80' })).toEqual({ plain: '80', typed: '80' });
  });
});
