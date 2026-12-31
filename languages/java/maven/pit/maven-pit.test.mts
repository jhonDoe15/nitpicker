import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { runPit } from './maven-pit.mts';
import { mutationThreads } from '../parallel/slots/tool-slots.mts';
import { textOf } from '../../../../shared/values/readers.mts';
import { temporaryProjectMaker } from '../../../../core/test-support/temporary-roots.mts';
import { mavenModule } from '../test-support/maven-module.mts';

const tree = temporaryProjectMaker('nitpicker-maven-pit-');
const SHORT_RUN_FLAGS = '-XX:TieredStopAtLevel=1,-XX:ReservedCodeCacheSize=240m';
const GIB = 1024 ** 3;

function pitTokens(configs: unknown): string[] {
  const root = tree({ 'classes/demo/A.class': '', 'test-classes/demo/ATest.class': '' });
  const calls: string[][] = [];
  runPit({
    module: mavenModule({
      basedir: root,
      outputDirectory: path.join(root, 'classes'),
      testOutputDirectory: path.join(root, 'test-classes'),
      sourceRoots: [],
      testJvmArgs: [],
    }),
    reportDir: root,
    tools: { pit: [] },
    configs,
    classpaths: { testRuntime: [] },
    isArchunit: () => false,
    spawn: (_command: string, [argumentFile]: readonly string[]) => {
      calls.push(readFileSync(textOf(argumentFile).slice(1), 'utf8').split('\n'));
      return { status: 0, stdout: '', stderr: '' };
    },
  });
  return (calls[0] ?? []).map((token) => token.slice(1, -1));
}

function valuesOf(tokens: readonly string[], option: string): (string | undefined)[] {
  return tokens.flatMap((token, index) => (token === option ? [tokens[index + 1]] : []));
}

describe('the speed settings of a PIT run', () => {
  it('runs a thread per tool slot and only the fast compiler in the minions', () => {
    const tokens = pitTokens({});

    expect(valuesOf(tokens, '--threads')).toEqual([String(mutationThreads())]);
    expect(valuesOf(tokens, '--jvmArgs')).toEqual([SHORT_RUN_FLAGS]);
  });

  it('counts a heap limit among the declared minion arguments', () => {
    const tokens = pitTokens({ pit: { arguments: ['--jvmArgs', `${SHORT_RUN_FLAGS},-Xmx1024g`] } });

    expect(valuesOf(tokens, '--threads')).toEqual(['2']);
  });

  it('keeps the thread count the build declares', () => {
    const tokens = pitTokens({ pit: { arguments: ['--threads', '1'] } });

    expect(valuesOf(tokens, '--threads')).toEqual(['1']);
  });
});

describe('mutationThreads', () => {
  it.each([
    [1, 2],
    [2, 2],
    [8, 8],
  ])('with %i tool slots is %i', (slots, threads) => {
    expect(mutationThreads(slots)).toBe(threads);
  });

  it.each([
    [['-Xmx4g'], 3],
    [['-Xmx1g', '-Xmx6g'], 2],
    [['-Xmx2048m'], 6],
    [['-Xmx1048576k'], 8],
    [['-Xmx1073741824'], 8],
    [['-Xmx64g'], 2],
    [['-Xss1m'], 8],
  ])('keeps the minion heaps of %j inside three quarters of the memory', (jvmArgs, threads) => {
    expect(mutationThreads(8, jvmArgs, 16 * GIB)).toBe(threads);
  });
});
