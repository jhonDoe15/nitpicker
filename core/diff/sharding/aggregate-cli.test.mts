import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { AGGREGATE_USAGE_TEXT } from '../../help/usage-text.mts';
import { runAggregateCli } from './aggregate-shards.mts';
import { fileURLToPath } from 'node:url';
import { captureOutput } from '../reporting/test-support/output-capture.mts';
import { analyzer, useShardFixtures, writeShard } from './test-support/shard-fixtures.mts';
import { fieldOf, parseJson } from '../../../shared/values/readers.mts';
import { checkoutModuleUrl } from '../../../shared/paths/checkout-module.mts';
import { loadLanguages, DEFAULT_PRESET } from '../../languages/language-table.mts';

await loadLanguages([DEFAULT_PRESET]);

const { createFixture } = useShardFixtures();

describe('quality shard aggregation command', () => {
  it('returns the combined enforceable gate status', () => {
    const fixture = createFixture();
    const analyzers = [analyzer('only')];
    writeShard(fixture.inputRoot, 0, {
      tools: ['only'],
      findings: [
        {
          tool: 'only',
          rule: 'example',
          path: 'src/main/example.ts',
          identity: 'example',
          message: 'example finding',
          classification: 'enforceable',
        },
      ],
    });
    const output = captureOutput();

    const exitCode = runAggregateCli({
      arguments_: ['--input-root', 'shards', '--shard-count', '1', '--output', 'combined'],
      currentProjectRoot: path.dirname(fixture.inputRoot),
      analyzers,
      stdout: output.stdout,
      stderr: output.stderr,
      environment: {},
    });

    expect(exitCode).toBe(1);
    expect(output.stdoutText).toEqual(`
Quality gate summary
✖ 1 new enforceable violation
  src/main/example.ts
    example finding [only/example]
Full diagnostics: ${fixture.outputRoot}/report.txt
`);
    expect(output.stdoutText).not.toContain('Per-tool counts:');
    expect(output.stderrText).toBe('');
  });
  it('writes the job summary and annotations of the combined run on GitHub Actions', () => {
    const fixture = createFixture();
    writeShard(fixture.inputRoot, 0, {
      tools: ['only'],
      findings: [
        {
          tool: 'only',
          rule: 'example',
          path: 'src/main/example.ts',
          identity: 'example',
          message: 'example finding',
          classification: 'enforceable',
        },
      ],
    });
    const summaryPath = path.join(path.dirname(fixture.inputRoot), 'summary.md');
    const output = captureOutput();

    runAggregateCli({
      arguments_: ['--input-root', 'shards', '--shard-count', '1', '--output', 'combined'],
      currentProjectRoot: path.dirname(fixture.inputRoot),
      analyzers: [analyzer('only')],
      stdout: output.stdout,
      stderr: output.stderr,
      environment: { GITHUB_ACTIONS: 'true', GITHUB_STEP_SUMMARY: summaryPath },
    });

    expect(output.stdoutText.split('\n').filter((line) => line.startsWith('::'))).toEqual([
      '::error file=src/main/example.ts,title=only/example::example finding',
    ]);
    expect(readFileSync(summaryPath, 'utf8').split('\n').slice(0, 3)).toEqual([
      '## nitpicker',
      '',
      '**✖ 1 new enforceable finding**',
    ]);
  });
  it.each([
    ['findings plus a tool error', true, true, 1],
    ['a tool error only', false, true, 2],
    ['findings only', true, false, 1],
    ['a clean run', false, false, 0],
  ])('exits per the combined result for %s', (_name, withFinding, withToolError, expected) => {
    const fixture = createFixture();
    const analyzers = [analyzer('only')];
    writeShard(fixture.inputRoot, 0, {
      tools: ['only'],
      findings: withFinding
        ? [
            {
              tool: 'only',
              rule: 'example',
              path: 'src/main/example.ts',
              identity: 'example',
              message: 'example finding',
              classification: 'enforceable',
            },
          ]
        : [],
      toolErrors: withToolError
        ? [{ tool: 'only', rule: 'tool-error', path: '', identity: 'boom', message: 'boom' }]
        : [],
      overallStatus: withToolError ? 'tool-error' : 'completed',
    });
    const output = captureOutput();

    const exitCode = runAggregateCli({
      arguments_: ['--input-root', 'shards', '--shard-count', '1', '--output', 'combined'],
      currentProjectRoot: path.dirname(fixture.inputRoot),
      analyzers,
      stdout: output.stdout,
      stderr: output.stderr,
      environment: {},
    });

    expect(exitCode).toBe(expected);
    const summary = parseJson(
      readFileSync(path.join(path.dirname(fixture.inputRoot), 'combined/summary.json'), 'utf8'),
    );
    expect(fieldOf(summary, 'overallStatus')).toBe(withToolError ? 'tool-error' : 'completed');
  });
  it('supports a concise color-free success summary', () => {
    const fixture = createFixture();
    const analyzers = [analyzer('only')];
    writeShard(fixture.inputRoot, 0, { tools: ['only'] });
    const output = captureOutput();

    const exitCode = runAggregateCli({
      arguments_: ['--input-root', 'shards', '--shard-count', '1', '--output', 'combined'],
      currentProjectRoot: path.dirname(fixture.inputRoot),
      analyzers,
      stdout: output.stdout,
      stderr: output.stderr,
      environment: { NO_COLOR: '1' },
    });

    expect(exitCode).toBe(0);
    expect(output.stdoutText).toEqual(`
Quality gate summary
✓ No new enforceable violations
Full diagnostics: ${fixture.outputRoot}/report.txt
`);
    expect(output.stdoutText).not.toContain('\u001B[');
    expect(output.stderrText).toBe('');
  });
  it('starts without importing any development dependency', () => {
    const fixture = createFixture();
    const loaderPath = path.join(path.dirname(fixture.inputRoot), 'block-packages-loader.mjs');
    writeFileSync(
      loaderPath,
      [
        'export function resolve(specifier, context, nextResolve) {',
        "  if (!specifier.startsWith('.') && !specifier.startsWith('/') &&",
        "      !specifier.startsWith('file:') && !specifier.startsWith('node:')) {",
        `    throw new Error(\`Blocked external package: \${specifier}\`);`,
        '  }',
        '  return nextResolve(specifier, context);',
        '}',
      ].join('\n'),
    );

    const result = spawnSync(
      process.execPath,
      [
        '--experimental-loader',
        loaderPath,
        fileURLToPath(checkoutModuleUrl(new URL('./aggregate-shards.mjs', import.meta.url))),
        '--help',
      ],
      { encoding: 'utf8', timeout: 60_000 },
    );

    expect(result.status, result.stderr).toBe(0);
    expect(result.stdout).toBe(AGGREGATE_USAGE_TEXT);
  });

  it('runs the command when node starts the module itself', async () => {
    const { argv, exitCode } = process;
    const written: unknown[] = [];
    const write = vi.spyOn(process.stdout, 'write').mockImplementation((chunk: unknown) => {
      written.push(chunk);
      return true;
    });
    process.argv = [
      process.execPath,
      fileURLToPath(new URL('./aggregate-shards.mts', import.meta.url)),
      '--help',
    ];
    vi.resetModules();
    try {
      await import('./aggregate-shards.mts');

      expect([process.exitCode, written.join('')]).toEqual([0, AGGREGATE_USAGE_TEXT]);
    } finally {
      write.mockRestore();
      process.argv = argv;
      process.exitCode = exitCode;
    }
  });
});
