import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { parseArguments } from './arguments.mts';
import { QUALITY_AREA_REPORTS, QUALITY_AREA_RUNNERS } from './registry.mts';
import { PACKAGE_ROOT } from '../../../../core/tooling/tool-resolution.mts';

const VALID: Readonly<Record<string, string>> = {
  '--analyzer-name': 'duplicates',
  '--kind': 'duplicates',
  '--project-root': PACKAGE_ROOT,
  '--policy-root': PACKAGE_ROOT,
  '--tool-root': PACKAGE_ROOT,
  '--snapshot': 'head',
};

function parse(overrides: Readonly<Record<string, string>> = {}): unknown {
  return parseArguments(Object.entries({ ...VALID, ...overrides }).flat(), {});
}

describe('the area an analyzer asks for', () => {
  it.each([...QUALITY_AREA_RUNNERS.keys(), ...QUALITY_AREA_REPORTS.keys()])('knows %s', (kind) => {
    expect(parseArguments(Object.entries({ ...VALID, '--kind': kind }).flat(), {}).kind).toBe(kind);
  });
});

describe('the arguments of a quality area that are refused', () => {
  it.each<readonly [Readonly<Record<string, string>>, string]>([
    [{ '--kind': 'spelling' }, 'Unsupported quality area: spelling'],
    [{ '--snapshot': 'tip' }, '--snapshot must be base or head'],
    [
      { '--tool-root': tmpdir() },
      '--tool-root must be the project checkout containing this adapter',
    ],
    [{ '--baseline-moves-file': PACKAGE_ROOT }, '--baseline-moves-file must be a file'],
    [
      { '--project-policy-root': path.join(PACKAGE_ROOT, 'package.json') },
      '--project-policy-root must be a directory',
    ],
    [{ '--analyzer-name': '' }, '--analyzer-name must be a non-empty string'],
    [{ '--unknown': 'x' }, 'Unknown quality-area adapter argument: --unknown'],
  ])('rejects %o', (overrides, message) => {
    expect(() => parse(overrides)).toThrow(message);
  });

  it('rejects a last argument without a value', () => {
    expect(() => parseArguments(['--kind'], {})).toThrow('--kind requires a value');
  });
});
