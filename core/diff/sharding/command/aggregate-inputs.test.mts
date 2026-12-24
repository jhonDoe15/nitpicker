import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { useGitFixtures } from '../../git/test-support/git-repository.mts';
import { captureOutput } from '../../reporting/test-support/output-capture.mts';
import { fieldOf, listOf, parseJson } from '../../../../shared/values/readers.mts';
import { loadLanguages, DEFAULT_PRESET } from '../../../languages/language-table.mts';
import { runAggregateCli } from '../aggregate-shards.mts';
import { analyzer, useShardFixtures, writeShard } from '../test-support/shard-fixtures.mts';

await loadLanguages([DEFAULT_PRESET]);

const { createFixture } = useShardFixtures();
const { createGitRepository } = useGitFixtures();

const ARGUMENTS = ['--input-root', 'shards', '--shard-count', '1', '--output', 'combined'];

function aggregate(
  root: string,
  analyzers: readonly ReturnType<typeof analyzer>[],
  extra: readonly string[] = [],
) {
  const output = captureOutput();
  const exitCode = runAggregateCli({
    arguments_: [...ARGUMENTS, ...extra],
    currentProjectRoot: root,
    analyzers,
    stdout: output.stdout,
    stderr: output.stderr,
    environment: {},
  });
  return { exitCode };
}

function toolErrors(root: string): readonly unknown[] {
  return listOf(parseJson(readFileSync(path.join(root, 'combined/tool-errors.json'), 'utf8')));
}

function shardedProject() {
  const fixture = createFixture();
  return { ...fixture, root: path.dirname(fixture.inputRoot) };
}

function shardedRepository() {
  const { root } = createGitRepository({ 'package.json': '{"name":"fixture"}\n' });
  return { root, inputRoot: path.join(root, 'shards') };
}

describe('quality shard aggregation inputs', () => {
  it('reports a bad command line before it has a report folder', () => {
    const output = captureOutput();

    const exitCode = runAggregateCli({ arguments_: ['--nope'], stderr: output.stderr });

    expect(exitCode).toBe(2);
    expect(output.stderrText.split(':')[0]).toBe('Quality shard aggregation failed');
  });

  it('aggregates the project around the current folder, with a policy root inside it', () => {
    const { inputRoot, root } = shardedRepository();
    writeShard(inputRoot, 0, { tools: ['only'] });
    const output = captureOutput();
    const cwd = vi.spyOn(process, 'cwd').mockReturnValue(root);

    try {
      const exitCode = runAggregateCli({
        arguments_: [...ARGUMENTS, '--policy-root', '.'],
        analyzers: [analyzer('only')],
        stdout: output.stdout,
        stderr: output.stderr,
        environment: {},
      });

      expect([exitCode, output.stderrText]).toEqual([0, '']);
    } finally {
      cwd.mockRestore();
    }
  });

  it('keeps a tool error without a message, and one error for a tool the shard already failed', () => {
    const { inputRoot, root } = shardedProject();
    writeShard(inputRoot, 0, { tools: ['only'], toolErrors: [{ tool: 'only' }] });
    const unresolved = {
      ...analyzer('only'),
      resolveVersion: () => {
        throw new Error('no version');
      },
    };

    const { exitCode } = aggregate(root, [unresolved]);

    expect(exitCode).toBe(2);
    expect(
      toolErrors(root).map((error) => [fieldOf(error, 'tool'), fieldOf(error, 'message')]),
    ).toEqual([['only', undefined]]);
  });

  it('refuses to resolve the head policy of shards that name no head commit', () => {
    const { inputRoot, root } = shardedRepository();
    writeShard(inputRoot, 0, { tools: ['only'], headSha: '' });
    const hashed = { ...analyzer('only'), resolveConfigurationHash: () => 'hash-only' };

    const { exitCode } = aggregate(root, [hashed]);

    expect(exitCode).toBe(2);
    expect(toolErrors(root).map((error) => fieldOf(error, 'message'))).toEqual([
      'Shard 0 has no headSha for policy resolution',
    ]);
  });

  it('leaves no report behind when the shards cannot be read', () => {
    const { root } = shardedRepository();

    expect(aggregate(root, [analyzer('only')])).toStrictEqual({ exitCode: 2 });
    expect(existsSync(path.join(root, 'combined/tool-errors.json'))).toBe(false);
  });
});
