import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { ENGINE_FINDINGS_FILE } from '../../../../shared/engine/engine-findings-file.mts';
import { scratchTrees } from '../../../../shared/test-support/scratch-trees.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import { fixReplay, type ReplayTools } from './fix-replay.mts';

const scratchTree = scratchTrees('nitpicker-fix-replay-');

const CONFIG = `export default [
  { files: ['**/*.ts'], rules: { 'no-var': 'error', 'no-debugger': 'error' } },
];
`;

type Replayed = Parameters<ReplayTools['replay']>[0];

function replayIn(projectRoot: string, environment: Environment) {
  const calls: Replayed[] = [];
  const tools: ReplayTools = {
    configPath: path.join(projectRoot, 'eslint.config.mjs'),
    replay: (pass) => {
      calls.push(pass);
      return Promise.resolve({
        environment: { [ENGINE_FINDINGS_FILE]: path.join(pass.directory, 'replay.jsonl') },
        coverage: { rules: new Set(), files: new Set() },
      });
    },
  };
  return { replay: fixReplay(projectRoot, environment, tools), calls };
}

describe('fixReplay', () => {
  it('replays nothing when there is no engine', async () => {
    const projectRoot = scratchTree({});

    expect(
      await fixReplay(projectRoot, { NITPICKER_ENGINE: 'off' })(['a.ts'], projectRoot),
    ).toBeUndefined();
  });
  it('replays the pass files on the engine, typed unless the run says otherwise', async () => {
    const projectRoot = scratchTree({
      'eslint.config.mjs': CONFIG,
      'src/a.ts': 'export const a = 1;\n',
    });
    const engine = { NITPICKER_ENGINE: process.execPath };
    const typed = replayIn(projectRoot, {
      ...engine,
      NITPICKER_DIFF_ESLINT_PROJECT_CONFIG: 'project.json',
    });
    const untyped = replayIn(projectRoot, { ...engine, NITPICKER_TYPED_LINT_ENGINE: 'off' });

    const replayFile = await typed.replay(['./src/a.ts'], '/pass');
    await untyped.replay(['src/a.ts'], '/pass');

    expect(replayFile).toBe(path.join('/pass', 'replay.jsonl'));
    expect(
      [...typed.calls, ...untyped.calls].map((call) => [
        call.plan.groups.map((group) => [group.files, Object.keys(group.rules)]),
        call.projectConfigPath,
        call.environment['NITPICKER_TYPED_LINT_ENGINE'],
        call.directory,
      ]),
    ).toEqual([
      [[[['src/a.ts'], ['no-debugger']]], 'project.json', 'always', '/pass'],
      [[[['src/a.ts'], ['no-debugger']]], undefined, 'off', '/pass'],
    ]);
  });
});
