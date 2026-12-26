import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { ENGINE_FINDINGS_FILE } from '../../../../shared/engine/engine-findings-file.mts';
import { scratchTrees } from '../../../../shared/test-support/scratch-trees.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import type { engineReplay } from '../../adapters/oxlint/run/engine-pass.mts';
import { withEngineNotices } from '../../../../shared/engine/notices/notice-scope.mts';
import { fixesInJavaScript, fixReplay } from './fix-replay.mts';
import { SELECTED_RULES_VARIABLE, selectedRulesOf, selectedRulesValue } from './fix-selection.mts';

const scratchTree = scratchTrees('nitpicker-fix-replay-');

const CONFIG = `export default [
  { files: ['**/*.ts'], rules: { 'no-var': 'error', 'no-debugger': 'error' } },
];
`;

type Replayed = Parameters<typeof engineReplay>[0];

function replayIn(projectRoot: string, environment: Environment) {
  const calls: Replayed[] = [];
  const configPath = path.join(projectRoot, 'eslint.config.mjs');
  const replay = fixReplay({ projectRoot, configPath, environment }, (pass) => {
    calls.push(pass);
    return Promise.resolve({
      environment: { [ENGINE_FINDINGS_FILE]: path.join(pass.directory, 'replay.jsonl') },
      coverage: { rules: new Set(), files: new Set() },
      narrowedKeys: [],
      unfilteredKeys: false,
      refused: new Map(),
    });
  });
  return { replay, calls };
}

describe('fixReplay', () => {
  it('says that the rules did not run when there is no engine, and replays no finding', async () => {
    const projectRoot = scratchTree({
      'eslint.config.mjs': CONFIG.replace('no-debugger', 'no-octal'),
      'src/a.ts': 'export const a = 1;\n',
    });
    const configPath = path.join(projectRoot, 'eslint.config.mjs');
    const environment = { NITPICKER_ENGINE: 'off' };
    const replay = fixReplay({ projectRoot, configPath, environment });

    const { value, runNotes } = await withEngineNotices(() => replay(['src/a.ts'], projectRoot));

    expect([value, runNotes.length]).toEqual([path.join(projectRoot, 'replay.jsonl'), 1]);
  });
  it('replays the pass files on the engine, typed when the project has a config', async () => {
    const projectRoot = scratchTree({
      'eslint.config.mjs': CONFIG,
      'src/a.ts': 'export const a = 1;\n',
    });
    const engine = { NITPICKER_ENGINE: process.execPath };
    const typed = replayIn(projectRoot, {
      ...engine,
      NITPICKER_DIFF_ESLINT_PROJECT_CONFIG: 'project.json',
    });
    const untyped = replayIn(projectRoot, engine);

    const replayFile = await typed.replay(['./src/a.ts'], '/pass');
    await untyped.replay(['src/a.ts'], '/pass');

    expect(replayFile).toBe(path.join('/pass', 'replay.jsonl'));
    expect(
      [...typed.calls, ...untyped.calls].map((call) => [
        call.plan.groups.map((group) => [group.files, Object.keys(group.rules)]),
        call.projectConfigPath,
        call.directory,
      ]),
    ).toEqual([
      [[[['src/a.ts'], ['no-debugger']]], 'project.json', '/pass'],
      [[[['src/a.ts'], ['no-debugger']]], undefined, '/pass'],
    ]);
  });
});

describe('which fixable rules a fix run keeps in JavaScript', () => {
  it('keeps the fixes of other plugins and replays our own rules', () => {
    const inJavaScript = fixesInJavaScript([]);

    expect([
      inJavaScript('no-useless-escape', 'code'),
      inJavaScript('nitpicker/no-comments', 'code'),
      inJavaScript('nitpicker/require-http-timeout', 'suggestions'),
    ]).toEqual([true, false, false]);
  });

  it('keeps the suggestions a plain fix run applies on its own', () => {
    expect(fixesInJavaScript([])('no-useless-escape', 'suggestions')).toBe(true);
  });

  it('keeps only the selected rules when the run fixes chosen rules', () => {
    const inJavaScript = fixesInJavaScript(['prefer-const']);

    expect([
      inJavaScript('prefer-const', 'code'),
      inJavaScript('no-useless-escape', 'suggestions'),
    ]).toEqual([true, false]);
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
