import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { ENGINE_FINDINGS_FILE } from '../../../../shared/engine/engine-findings-file.mts';
import { scratchTrees } from '../../../../shared/test-support/scratch-trees.mts';
import { noteEngineFailure } from '../../../../shared/engine/notices/notice-scope.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import { fixesInJavaScript, fixReplay, type ReplayTools } from './fix-replay.mts';
import { SELECTED_RULES_VARIABLE, selectedRulesOf, selectedRulesValue } from './fix-selection.mts';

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
        narrowedKeys: [],
        unfilteredKeys: false,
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

describe('fixReplay when the engine fails', () => {
  it('replays nothing for the pass', async () => {
    const projectRoot = scratchTree({
      'eslint.config.mjs': CONFIG,
      'src/a.ts': 'export const a = 1;\n',
    });
    const step = { step: 'lint', tool: 'eslint', label: 'ESLint', unchecked: 'The lint rules' };
    const tools: ReplayTools = {
      configPath: path.join(projectRoot, 'eslint.config.mjs'),
      replay: (pass) => {
        noteEngineFailure(step, 'the engine ended with status 1');
        return Promise.resolve({
          environment: { [ENGINE_FINDINGS_FILE]: path.join(pass.directory, 'replay.jsonl') },
          coverage: { rules: new Set(), files: new Set() },
          narrowedKeys: [],
          unfilteredKeys: false,
        });
      },
    };

    expect(
      await fixReplay(
        projectRoot,
        { NITPICKER_ENGINE: process.execPath },
        tools,
      )(['src/a.ts'], '/pass'),
    ).toBeUndefined();
  });
});

describe('which fixable rules a fix run keeps in JavaScript', () => {
  it('keeps code fixes the engine lacks and replays rules that only suggest', () => {
    const inJavaScript = fixesInJavaScript([]);

    expect([
      inJavaScript('nitpicker/no-wasted-collection-step', 'code'),
      inJavaScript('nitpicker/no-comments', 'code'),
      inJavaScript('nitpicker/unbounded-fan-out', 'suggestions'),
      inJavaScript('nitpicker/require-http-timeout', 'suggestions'),
    ]).toEqual([true, false, false, false]);
  });

  it('keeps the suggestions a plain fix run applies on its own', () => {
    expect(fixesInJavaScript([])('no-useless-escape', 'suggestions')).toBe(true);
  });

  it('keeps only the selected rules when the run fixes chosen rules', () => {
    const inJavaScript = fixesInJavaScript(['nitpicker/unbounded-fan-out']);

    expect([
      inJavaScript('nitpicker/unbounded-fan-out', 'suggestions'),
      inJavaScript('nitpicker/no-wasted-collection-step', 'code'),
      inJavaScript('no-useless-escape', 'suggestions'),
    ]).toEqual([true, false, false]);
  });

  it('replays a selected rule whose fixes are on the engine', () => {
    expect(fixesInJavaScript(['nitpicker/no-comments'])('nitpicker/no-comments', 'code')).toBe(
      false,
    );
  });
});

describe('the selected rules handed to the fix worker', () => {
  it('reads back the rules it wrote and none when unset', () => {
    const value = selectedRulesValue(['nitpicker/no-io-in-loop']);

    expect([selectedRulesOf({ [SELECTED_RULES_VARIABLE]: value }), selectedRulesOf({})]).toEqual([
      ['nitpicker/no-io-in-loop'],
      [],
    ]);
  });
});
