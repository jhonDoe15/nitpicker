import { describe, expect, it } from 'vitest';
import { parseAnalyzerReport, parseFinding } from '../../../comparison/finding-schema.mts';
import { parseFix } from '../../../comparison/schema/fix-field.mts';
import { parseAnalyzerReportKeepingValid } from '../../../comparison/schema/invalid-findings.mts';
import { parseLineRanges } from '../../../comparison/schema/not-run-fields.mts';
import { parseRatchet } from '../../../comparison/schema/ratchet-field.mts';

const base = {
  tool: 'tool',
  rule: 'rule',
  path: 'src/a.ts',
  identity: 'id',
  message: 'Fix it.',
  classification: 'enforceable',
};

const cause = (unit: unknown) => ({ folders: ['src'], units: [unit] });

describe('finding field validation', () => {
  it.each([
    ['text', 'finding must be an object'],
    [[base], 'finding must be an object'],
    [{ ...base, location: 3 }, 'finding.location must be an object'],
    [{ ...base, anchor: 'a' }, 'finding.anchor must be an object'],
    [
      { ...base, anchor: { key: 'a', requireUnchangedLine: 1 } },
      'finding.anchor.requireUnchangedLine must be a boolean',
    ],
    [
      { ...base, anchor: { key: 'a', otherKeys: 'b' } },
      'finding.anchor.otherKeys must be an array',
    ],
    [{ ...base, tokens: 'a' }, 'finding.tokens must be an array'],
    [{ ...base, cause: { folders: [] } }, 'finding.cause must be { folders, units }'],
    [
      { ...base, cause: cause('src') },
      'finding.cause.units[0] must be { unit, folders, files, count }',
    ],
    [
      { ...base, cause: { folders: 'src', units: [] } },
      'finding.cause.folders must be an array of paths',
    ],
  ])('rejects %j', (value, message) => {
    expect(() => parseFinding(value)).toThrow(new TypeError(message));
  });

  it('leaves out an anchor line requirement that is off', () => {
    const parsed = parseFinding({ ...base, anchor: { key: 'a', requireUnchangedLine: false } });

    expect(parsed.anchor).toStrictEqual({ key: 'a' });
  });

  it('keeps every key of an anchor', () => {
    const anchor = { key: 'a', otherKeys: ['b', 'c'], moveKey: 'd', requireUnchangedLine: true };

    expect(parseFinding({ ...base, anchor }).anchor).toStrictEqual(anchor);
  });

  it('rejects a report without a findings array', () => {
    expect(() => parseAnalyzerReport({}, 'eslint')).toThrow(
      new TypeError('eslint output must contain a findings array'),
    );
  });
});

describe('finding fix validation', () => {
  const fix = { recipe: 'r', safety: 'safe' };

  it.each([
    ['fix', 'fix must be an object'],
    [{ ...fix, edits: ['x'] }, 'fix.edits[0] must be an object'],
    [
      { ...fix, edits: [{ type: 'write', path: 'a.ts', text: 1 }] },
      'fix.edits[0].text must be a string',
    ],
    [
      { ...fix, edits: [{ type: 'replace', path: 'a.ts', text: '', start: 2, end: 1 }] },
      'fix.edits[0].end must not be before start',
    ],
  ])('rejects %j', (value, message) => {
    expect(() => parseFix(value, 'fix')).toThrow(new TypeError(message));
  });
});

describe('finding ratchet validation', () => {
  const ratchet = { key: 'k', value: 1 };

  it.each([
    [
      { ...ratchet, worseMessage: 'worse', worseAllowedForm: 'other' },
      'ratchet.worseAllowedForm is not part of worseMessage',
    ],
    [
      { ...ratchet, growthAllowedForm: 'other' },
      'ratchet.growthAllowedForm is not part of growthAdvice',
    ],
    [{ ...ratchet, divisible: 'yes' }, 'ratchet.divisible must be a boolean'],
    [{ ...ratchet, mustKeepUnchangedLines: {} }, 'ratchet.mustKeepUnchangedLines must be an array'],
  ])('rejects %j', (value, message) => {
    expect(() => parseRatchet(value, 'ratchet')).toThrow(new TypeError(message));
  });

  it('rejects a line range that is not an object', () => {
    expect(() => parseLineRanges([1], 'ranges')).toThrow(
      new TypeError('ranges[0] must be an object'),
    );
  });
});

describe('a report that keeps its valid findings', () => {
  it('names a finding without a tool after the analyzer', () => {
    const report = parseAnalyzerReportKeepingValid({ findings: [{ rule: 'r' }] }, 'eslint');

    expect(report.findings.map(({ tool, rule }) => [tool, rule])).toStrictEqual([
      ['eslint', 'invalid-finding'],
    ]);
  });

  it('passes on an error that is not about the shape of a finding', () => {
    const broken = {
      get tool(): string {
        throw new Error('unreadable');
      },
    };

    expect(() => parseAnalyzerReportKeepingValid({ findings: [broken] }, 'eslint')).toThrow(
      new Error('unreadable'),
    );
  });
});
