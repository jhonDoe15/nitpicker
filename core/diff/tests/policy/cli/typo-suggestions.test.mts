import { describe, expect, it } from 'vitest';
import { missingPathHint, parseArguments } from '../../../../command/arguments.mts';
import { runBaseCommand } from '../../../../command/base.mts';
import { runCacheCommand } from '../../../../command/cache.mts';
import { captureOutput } from '../../../reporting/test-support/output-capture.mts';
import { parseArguments as parseAggregateArguments } from '../../../sharding/arguments.mts';

function withOutput(arguments_: readonly string[]) {
  const output = captureOutput();
  return { arguments_, environment: {}, stdout: output.stdout, stderr: output.stderr };
}

const HELP = 'Run nitpicker --help for the options.';
const CACHE_USAGE =
  'Usage: nitpicker cache publish [--analyzer <name>]... [--shard-count <n> --shard-index <i>]';

describe('argument typos', () => {
  it.each([
    [
      ['--analyser', 'eslint-lint'],
      `Unknown argument: --analyser. Did you mean --analyzer? ${HELP}`,
    ],
    [['--defer-exits'], `Unknown argument: --defer-exits. Did you mean --defer-exit? ${HELP}`],
    [['--verbose'], `Unknown argument: --verbose. ${HELP}`],
    [['--cache'], `Unknown argument: --cache. ${HELP}`],
    [
      ['--fix', 'base'],
      `Unknown argument: base. A subcommand goes first, as in nitpicker base. ${HELP}`,
    ],
  ])('names the closest option for %j', (arguments_, message) => {
    expect(() => parseArguments(arguments_)).toThrow(message);
  });

  it.each([
    ['caches', '. Did you mean cache? Run nitpicker --help for the options.'],
    ['agregate', '. Did you mean aggregate? Run nitpicker --help for the options.'],
    ['all', '. Did you mean --all? Run nitpicker --help for the options.'],
    ['report', ''],
  ])(
    'reads the word %s as a path and hints at the closest option when it matches no file',
    (word, hint) => {
      expect(parseArguments([word]).paths).toEqual([word]);
      expect(missingPathHint(word)).toBe(hint);
    },
  );

  it('suggests the aggregate options', () => {
    expect(() => parseAggregateArguments(['--input-rot', 'reports'])).toThrow(
      'Unknown argument: --input-rot. Did you mean --input-root? Run nitpicker aggregate --help for the options.',
    );
    expect(() => parseAggregateArguments(['--verbose'])).toThrow(
      'Unknown argument: --verbose. Run nitpicker aggregate --help for the options.',
    );
  });

  it('suggests the cache subcommand and its options', async () => {
    await expect(runCacheCommand(withOutput(['publsh']))).rejects.toThrow(
      `Unknown cache command: publsh. Did you mean publish? ${CACHE_USAGE}`,
    );
    await expect(runCacheCommand(withOutput(['clear']))).rejects.toThrow(
      `Unknown cache command: clear. ${CACHE_USAGE}`,
    );
    await expect(runCacheCommand(withOutput(['publish', '--analyser']))).rejects.toThrow(
      `Unknown argument: --analyser. Did you mean --analyzer? ${CACHE_USAGE}`,
    );
    await expect(runCacheCommand(withOutput([]))).rejects.toThrow(CACHE_USAGE);
  });

  it('suggests --base for the base subcommand', () => {
    expect(() => runBaseCommand(withOutput(['--bas', 'main']))).toThrow(
      'Unknown argument: --bas. Did you mean --base? Usage: nitpicker base [--base <ref>]',
    );
  });
});
