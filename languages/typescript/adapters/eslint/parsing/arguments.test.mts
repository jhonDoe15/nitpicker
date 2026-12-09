import { mkdirSync, mkdtempSync, rmSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { PACKAGE_ROOT } from '../../../../../core/tooling/tool-resolution.mts';
import { realTemporaryDirectory } from '../../../../../core/tooling/temporary-files.mts';
import { parseArguments } from '../arguments.mts';

const baseRoot = path.join(
  mkdtempSync(path.join(realTemporaryDirectory(), 'nitpicker-diff-')),
  'base',
);
mkdirSync(baseRoot);

afterAll(() => {
  rmSync(path.dirname(baseRoot), { recursive: true, force: true });
});

function validArguments(overrides: Record<string, string> = {}): string[] {
  const values: Record<string, string> = {
    '--analyzer-name': 'eslint-lint',
    '--project-root': baseRoot,
    '--policy-root': baseRoot,
    '--tool-root': PACKAGE_ROOT,
    '--config': 'eslint.config.mts',
    '--pattern': 'src/**/*.ts',
    ...overrides,
  };
  return Object.entries(values).flat();
}

describe('ESLint adapter argument parsing', () => {
  it('parses a complete argument list', () => {
    expect(parseArguments(validArguments(), { NITPICKER_ANALYZER_TIMEOUT_MS: '5000' })).toEqual({
      analyzerName: 'eslint-lint',
      projectRoot: baseRoot,
      policyRoot: baseRoot,
      liveProjectRoot: PACKAGE_ROOT,
      toolRoot: PACKAGE_ROOT,
      configRelativePath: 'eslint.config.mts',
      timeoutMs: 5000,
      eslintCliPath: undefined,
      environment: {},
      patterns: ['src/**/*.ts'],
      policyFiles: [],
    });
  });

  it('parses optional arguments', () => {
    const options = parseArguments([
      ...validArguments({
        '--policy-root': PACKAGE_ROOT,
        '--live-project-root': baseRoot,
        '--timeout-ms': '1234',
        '--eslint-cli': path.join(PACKAGE_ROOT, 'package.json'),
      }),
      '--environment',
      'NAME=a=b',
      '--policy-file',
      './rules/a.mts',
    ]);
    expect(options).toEqual({
      analyzerName: 'eslint-lint',
      projectRoot: baseRoot,
      policyRoot: PACKAGE_ROOT,
      liveProjectRoot: baseRoot,
      toolRoot: PACKAGE_ROOT,
      configRelativePath: 'eslint.config.mts',
      timeoutMs: 1234,
      eslintCliPath: path.join(PACKAGE_ROOT, 'package.json'),
      environment: { NAME: 'a=b' },
      patterns: ['src/**/*.ts'],
      policyFiles: ['rules/a.mts'],
    });
  });

  it('rejects unknown arguments', () => {
    expect(() => parseArguments([...validArguments(), '--bogus', 'x'])).toThrow(
      'Unknown ESLint adapter argument: --bogus',
    );
  });

  it('rejects an argument without a value', () => {
    expect(() => parseArguments([...validArguments(), '--config'])).toThrow(
      '--config requires a value',
    );
  });

  it('rejects malformed environment entries', () => {
    expect(() => parseArguments([...validArguments(), '--environment', '=x'])).toThrow(
      '--environment requires NAME=value',
    );
  });

  it('requires at least one pattern', () => {
    expect(() => parseArguments(Object.entries({ '--config': 'a' }).flat())).toThrow(
      'ESLint adapter requires at least one --pattern',
    );
  });

  it('requires every mandatory argument', () => {
    expect(() => parseArguments(validArguments({ '--analyzer-name': '' }))).toThrow(
      '--analyzer-name is required',
    );
    expect(() => parseArguments(['--pattern', 'a', '--analyzer-name', 'x'])).toThrow(
      '--project-root is required',
    );
  });

  it('rejects a tool root that is not this checkout', () => {
    expect(() => parseArguments(validArguments({ '--tool-root': baseRoot }))).toThrow(
      '--tool-root must be the project checkout containing this adapter',
    );
  });

  it('rejects an ESLint CLI outside the checkout or that is not a file', () => {
    expect(() => parseArguments(validArguments({ '--eslint-cli': baseRoot }))).toThrow(
      `--eslint-cli must stay within ${PACKAGE_ROOT}`,
    );
    expect(() =>
      parseArguments(validArguments({ '--eslint-cli': path.join(PACKAGE_ROOT, 'languages') })),
    ).toThrow('--eslint-cli must be a regular file');
  });

  it('rejects patterns leaving the snapshot', () => {
    expect(() => parseArguments(validArguments({ '--pattern': 'a/../..' }))).toThrow(
      '--pattern must stay within the analyzed snapshot',
    );
  });
});
