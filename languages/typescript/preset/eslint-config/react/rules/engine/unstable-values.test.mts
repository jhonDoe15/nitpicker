import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { Linter, type Rule } from 'eslint';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { replayEngineFindingsFrom } from '../../../../../../../shared/engine/engine-findings-file.mts';
import { replayDecorationOf } from '../../../../eslint-plugin/replay/decorations/replay-decoration.mts';
import { writeReplay } from '../../../../eslint-plugin/replay/replay-file.mts';
import { writeFileTree } from '../../../../../adapters/test-support/file-tree.mts';
import { reactXRuleSource } from './unstable-values.mts';

const listeners: Rule.RuleListener = {};
const rule: Rule.RuleModule = { meta: { type: 'problem' }, create: () => listeners };

function isContext(value: object): value is Rule.RuleContext {
  return 'settings' in value && 'options' in value;
}

function contextOf(settings: Rule.RuleContext['settings']): Rule.RuleContext {
  const context = { settings, options: [] };
  if (!isContext(context)) {
    throw new Error('The context lost its shape.');
  }
  return context;
}

describe('the rule a react-x rule runs as', () => {
  it('is the ESLint rule itself when the engine does not answer that rule', () => {
    expect(reactXRuleSource('react-x/a-rule-the-engine-does-not-run', rule)).toBe(rule);
  });

  it('is a replay of the engine, with the same meta, when the engine answers that rule', () => {
    const replayed = reactXRuleSource('react-dom/no-script-url', rule);

    expect([replayed === rule, replayed.meta === rule.meta]).toEqual([false, true]);
  });

  it('runs the ESLint rule for a gated rule whose react-x settings hold more than a version', () => {
    const gated = reactXRuleSource('react-x/no-unstable-context-value', rule);

    expect(gated.create(contextOf({ 'react-x': { compilationMode: 'all' } }))).toBe(listeners);
  });
});

const GATED = 'react-x/no-unstable-context-value';
const detected = (version: string) => ({
  'node_modules/react/index.js': `exports.version = ${version};`,
});

describe('the gated rule replayed by the engine', () => {
  let folder: string;

  beforeAll(() => {
    folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-unstable-values-'));
    const file = path.join(folder, 'replay.jsonl');
    writeReplay(file, {
      file: ['a.ts'],
      ownFile: ['a.ts'],
      rule: [GATED],
      typedFile: [],
      typedRule: [],
      finding: [
        ['a.ts', GATED, 1, 1, 'plain'],
        ['a.ts', GATED, 2, 1, 'from 19', undefined, undefined, [['react-major-at-least', '19']]],
        [
          'a.ts',
          GATED,
          3,
          1,
          'other value',
          undefined,
          undefined,
          [['react-major-at-least', '18']],
        ],
        ['a.ts', GATED, 4, 1, 'other kind', undefined, undefined, [['unknown', '19']]],
      ],
    });
    replayEngineFindingsFrom(file);
  });

  afterAll(() => {
    replayEngineFindingsFrom(undefined);
    rmSync(folder, { recursive: true, force: true });
  });

  function lines(settings: Rule.RuleContext['settings']): string[] {
    const gated = reactXRuleSource(GATED, rule);
    return new Linter({ cwd: folder })
      .verify(
        'const value = 1;\n',
        [
          {
            files: ['**/*.ts'],
            plugins: { x: { rules: { gate: gated } } },
            rules: { 'x/gate': 'error' },
            settings,
          },
        ],
        path.join(folder, 'a.ts'),
      )
      .map(({ message, line }) => `${String(line)} ${message}`);
  }

  it.each([
    ['from 19', '19.1.0', ['1 plain', '2 from 19']],
    ['a bare major 19', '19', ['1 plain', '2 from 19']],
    ['a 19.0 release candidate', '19.0.0-rc.1', ['1 plain']],
    ['a 19.0.0 release', '19.0.0', ['1 plain', '2 from 19']],
    ['a later major', '20', ['1 plain', '2 from 19']],
    ['before 19', '18.3.1', ['1 plain']],
  ])('replays the rows that hold for %s', (_name, version, expected) => {
    expect(lines({ 'react-x': { version } })).toEqual(expected);
  });
});

describe('the decoration of the gated rule', () => {
  const gated = reactXRuleSource(GATED, rule);
  const decorationFor = (
    settings: Rule.RuleContext['settings'],
    options: readonly unknown[] = [],
  ) => replayDecorationOf(gated, { options, settings });

  it.each([
    ['a release candidate of 19.0', '19.0.0-rc.1', 'react-before-19'],
    ['a 19.0.0 release', '19.0.0', 'react-19'],
    ['a 19.0.1 patch', '19.0.1', 'react-19'],
    ['a 19.1 minor', '19.1', 'react-19'],
    ['a bare 19', '19', 'react-19'],
    ['an older major', '17.0.2', 'react-before-19'],
    ['a newer major', '20.0.0', 'react-19'],
  ])('holds %s as %s', (_name, version, holds) => {
    expect(decorationFor({ 'react-x': { version } })).toEqual({ suffixes: [], holds });
  });

  it.each([
    ['a version that is not text', { version: 19 }],
    ['settings with more than a version', { version: '19.0.0', compilationMode: 'all' }],
    ['settings that are not an object', 'detect'],
    ['a version that cannot be read', { version: 'latest' }],
  ])('is not given for %s', (_name, own) => {
    expect(decorationFor({ 'react-x': own })).toBeUndefined();
  });

  it('is not given when the rule has safe default props', () => {
    const options = [{ safeDefaultProps: ['a'] }];
    expect(decorationFor({ 'react-x': { version: '19.1.0' } }, options)).toBeUndefined();
  });

  function withInstalled(files: Readonly<Record<string, string>>, check: () => void): void {
    const installed = mkdtempSync(path.join(tmpdir(), 'nitpicker-detected-react-'));
    writeFileTree(installed, files);
    vi.spyOn(process, 'cwd').mockReturnValue(installed);
    try {
      check();
    } finally {
      vi.restoreAllMocks();
      rmSync(installed, { recursive: true, force: true });
    }
  }

  it.each([
    ['no settings', {}, '19.2.0', 'react-19'],
    ['a detect version', { 'react-x': { version: 'detect' } }, '17.0.2', 'react-before-19'],
    ['an empty version', { 'react-x': { version: '' } }, '18.0.0', 'react-before-19'],
    ['no version', { 'react-x': {} }, '19.0.0', 'react-19'],
  ])('reads the installed React for %s', (_name, settings, version, holds) => {
    withInstalled(detected(JSON.stringify(version)), () => {
      expect(decorationFor(settings)).toEqual({ suffixes: [], holds });
    });
  });

  it.each([
    ['an installed React without a version', detected('{}')],
    ['no installed React', {}],
  ])('falls back to the newest React for %s', (_name, files) => {
    withInstalled(files, () => {
      expect(decorationFor({})).toEqual({ suffixes: [], holds: 'react-19' });
    });
  });
});
