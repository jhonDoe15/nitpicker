import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { insideFolder } from '../../../../shared/paths/contained-path.mts';
import type { RunnerAnalyzer } from './configure-types.mts';
import { configureRunnerAnalyzer } from './configure-runner.mts';

const BASE_HASH = 'base-hash';
const analyzer: RunnerAnalyzer = {
  name: 'demo',
  configurationHash: BASE_HASH,
  createInvocation: (context) => ({ args: ['run', context.projectRoot] }),
};
const CONTEXT = { projectRoot: '/project', toolRoot: '/tool' };

let policyRoot: string;
let secondRoot: string;

beforeEach(() => {
  policyRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-configure-runner-'));
  secondRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-configure-runner-'));
  for (const root of [policyRoot, secondRoot]) {
    mkdirSync(insideFolder(root, 'config', 'config'));
    writeFileSync(insideFolder(root, 'config/a.txt', 'file'), 'a');
  }
  writeFileSync(insideFolder(secondRoot, 'config/a.txt', 'file'), 'changed');
});

afterEach(() => {
  rmSync(policyRoot, { recursive: true, force: true });
  rmSync(secondRoot, { recursive: true, force: true });
});

function resolved(root: string, directories: string[], files: string[] = []): string {
  const configured = configureRunnerAnalyzer(
    analyzer,
    { exclude: ['dist'], styleFiles: () => files },
    { projectConfigDirectories: () => directories },
  );
  return configured.resolveConfigurationHash?.(root) ?? '';
}

describe('configureRunnerAnalyzer', () => {
  it('returns the analyzer itself when nothing is configured', () => {
    expect(configureRunnerAnalyzer(analyzer, {})).toBe(analyzer);
  });

  it('appends the adapter, context and language arguments to the invocation', () => {
    const configured = configureRunnerAnalyzer(
      analyzer,
      { exclude: ['dist'] },
      { movesArguments: () => ['--moves', 'm'] },
    );

    expect(
      configured.createInvocation({
        ...CONTEXT,
        snapshot: 'base',
        projectPolicyRoot: '/policy',
        baselineRoot: '/baseline',
        logRoot: '/logs',
        logLabel: 'label',
      }).args,
    ).toEqual([
      'run',
      '/project',
      '--exclude',
      'dist',
      '--snapshot',
      'base',
      '--policy-root',
      '/policy',
      '--baseline-root',
      '/baseline',
      '--log-root',
      '/logs',
      '--log-label',
      'label',
      '--moves',
      'm',
    ]);
    expect(configured.createInvocation(CONTEXT).args).toEqual([
      'run',
      '/project',
      '--exclude',
      'dist',
      '--snapshot',
      'head',
      '--moves',
      'm',
    ]);
  });

  it('tells the head snapshot alone where the project itself is', () => {
    const configured = configureRunnerAnalyzer(analyzer, { exclude: ['dist'] });
    const live = { ...CONTEXT, liveProjectRoot: '/live' };

    const common = ['run', '/project', '--exclude', 'dist', '--snapshot'];

    expect(configured.createInvocation(live).args).toEqual([
      ...common,
      'head',
      '--live-root',
      '/live',
    ]);
    expect(configured.createInvocation({ ...live, snapshot: 'base' }).args).toEqual([
      ...common,
      'base',
    ]);
  });

  it('keeps the base hash and records the inventory when only a legacy inventory is set', () => {
    const configured = configureRunnerAnalyzer(analyzer, { legacyInventory: 'legacy.json' });

    expect(configured.configurationHash).toBe(BASE_HASH);
    expect(configured['legacyInventory']).toBe('legacy.json');
  });

  it('resolves no project hash when nothing project specific is configured', () => {
    const configured = configureRunnerAnalyzer(analyzer, { exclude: ['dist'] });

    expect(configured.resolveConfigurationHash).toBeUndefined();
  });

  it('changes the hash with the content of the files under a project config directory', () => {
    expect(resolved(policyRoot, ['config'])).toMatch(/^[0-9a-f]{64}$/u);
    expect(resolved(policyRoot, ['config'])).not.toBe(resolved(secondRoot, ['config']));
  });

  it('ignores a project config directory outside the policy root or missing', () => {
    const empty = resolved(policyRoot, []);

    expect(resolved(policyRoot, ['../outside'])).toBe(empty);
    expect(resolved(policyRoot, ['missing'])).toBe(empty);
  });

  it('skips a named style file that does not exist', () => {
    const empty = resolved(policyRoot, []);
    const missing = path.join(policyRoot, 'gone.cfg');

    expect(resolved(policyRoot, [], [missing])).toBe(empty);
    expect(resolved(policyRoot, [], [path.join(policyRoot, 'config/a.txt')])).not.toBe(empty);
  });

  it('mixes the declared digest into the hash', () => {
    const configured = configureRunnerAnalyzer(
      analyzer,
      { exclude: ['dist'] },
      { declaredDigest: () => () => 'digest' },
    );

    expect(configured.resolveConfigurationHash?.(policyRoot)).not.toBe(resolved(policyRoot, []));
  });
});
