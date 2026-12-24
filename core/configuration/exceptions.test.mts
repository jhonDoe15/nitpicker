import { describe, expect, it } from 'vitest';
import { exceptionEntryText } from '../../shared/messages/exception-sentence.mts';
import { exceptionMatcher } from '../../shared/rules/exceptions.mts';
import { parseJson, textOf } from '../../shared/values/readers.mts';
import { validateConfig } from './validate.mts';

describe('hygiene exceptions', () => {
  const exception = (rule: string) => ({ rule, paths: ['config/**'], reason: 'Fixture' });

  it.each([
    'committed-env-file',
    'committed-private-key',
    'committed-binary',
    'large-file',
    'committed-build-output',
  ])('accepts an exception for %s in every preset', (rule) => {
    const configs = ['typescript', 'javascript', 'java', 'kotlin', 'python'].map((preset) => ({
      preset,
      exceptions: [exception(rule)],
    }));
    expect(configs.map(validateConfig)).toEqual(configs);
  });

  it.each(['unused-dependency', 'unlisted-dependency', 'unresolved-import'])(
    'keeps the package rule %s to the TypeScript and JavaScript presets',
    (rule) => {
      const config = { preset: 'typescript', exceptions: [exception(rule)] };
      expect(validateConfig(config)).toEqual(config);
      expect(() => validateConfig({ preset: 'python', exceptions: [exception(rule)] })).toThrow(
        '"exceptions" is not supported with "preset": "python"',
      );
      expect(() => validateConfig({ preset: 'java', exceptions: [exception(rule)] })).toThrow(
        /"exceptions\[0\]\.rule" must name a finding as it is printed/u,
      );
    },
  );
});

describe('exceptions for a rule the preset does not run', () => {
  const validated = (preset: string | undefined, rule: string) => () =>
    validateConfig({
      ...(preset === undefined ? {} : { preset }),
      exceptions: [{ rule, paths: ['src/**'], reason: 'Fixture' }],
    });

  it.each([
    ['typescript', 'integer-slip'],
    [undefined, 'integer-slip'],
    ['javascript', 'structure/integer-slip'],
    ['java', 'structure/lossy-json-type'],
    ['kotlin', 'structure/refused-member'],
  ])('refuses, with the %s preset, %s', (preset, rule) => {
    expect(validated(preset, rule)).toThrow(
      `is "${rule}", which is not supported with "preset": "${preset ?? 'typescript'}": ` +
        'that preset does not run the rule, so the exception would lift nothing',
    );
  });

  it.each([
    ['java', 'lossy-json-type'],
    ['go', 'shallow-module'],
    ['rust', 'data-clump'],
  ])('leaves out of the rules it names, with the %s preset, %s', (preset, rule) => {
    const refusal = validated(preset, rule);

    expect(refusal).toThrow('or one of function-lines-limit');
    expect(refusal).not.toThrow(new RegExp(`or one of .*\\b${rule}\\b`, 'u'));
  });

  it.each([
    ['java', 'integer-slip'],
    ['kotlin', 'integer-slip'],
    ['kotlin', 'unread-setting'],
    ['go', 'integer-slip'],
    ['rust', 'shallow-module'],
    ['javascript', 'lossy-json-type'],
  ])('takes, with the %s preset, %s', (preset, rule) => {
    expect(validated(preset, rule)).not.toThrow();
  });
});

describe('package exceptions', () => {
  const entry = (fields: Readonly<Record<string, unknown>>) => ({
    paths: ['package.json'],
    reason: 'Loaded by a plugin',
    ...fields,
  });

  it('accepts a packages list for the package rules', () => {
    const config = {
      preset: 'typescript',
      exceptions: [entry({ rule: 'unused-dependency', packages: ['left-pad'] })],
    };

    expect(validateConfig(config)).toEqual(config);
  });

  it('rejects a packages list on other rules, or an empty one', () => {
    expect(() =>
      validateConfig({ exceptions: [entry({ rule: 'large-file', packages: ['a'] })] }),
    ).toThrow(
      'nitpicker.config.json: "exceptions[0].packages" is only for the rules unused-dependency, unlisted-dependency, unresolved-import',
    );
    expect(() =>
      validateConfig({ exceptions: [entry({ rule: 'unused-dependency', packages: [] })] }),
    ).toThrow('nitpicker.config.json: "exceptions[0].packages" needs at least one package name');
    expect(() =>
      validateConfig({ exceptions: [entry({ rule: 'unused-dependency', packages: [''] })] }),
    ).toThrow(
      'nitpicker.config.json: "exceptions[0].packages" must be an array of non-empty strings',
    );
  });
});

function liftOf(rule: string, paths: readonly string[] = ['src/legacy/**']) {
  return { exceptions: [{ rule, paths, reason: 'legacy code' }] };
}

describe('config exceptions', () => {
  it.each([['typescript'], ['javascript']])(
    'sends doc-comment-content to nitpicker/no-comments with the %s preset',
    (preset) => {
      expect(() => validateConfig({ preset, ...liftOf('doc-comment-content') })).toThrow(
        `nitpicker.config.json: "exceptions[0].rule" names doc-comment-content, which the ${preset} preset reports as nitpicker/no-comments: name "nitpicker/no-comments" instead`,
      );
      expect(() => validateConfig({ preset, ...liftOf('facts/doc-comment-content') })).toThrow(
        `nitpicker.config.json: "exceptions[0].rule" names facts/doc-comment-content, which the ${preset} preset reports as nitpicker/no-comments: name "nitpicker/no-comments" instead`,
      );
      expect(() => validateConfig({ preset, ...liftOf('nitpicker/no-comments') })).not.toThrow();
    },
  );

  it('rejects a path glob of a nitpicker rule that can never match', () => {
    expect(() => validateConfig(liftOf('test-only-export', ['./src/legacy/**']))).toThrow(
      'nitpicker.config.json: "exceptions[0].paths" glob "./src/legacy/**" can never match: drop the leading "./": globs match from the project root',
    );
    expect(() => validateConfig(liftOf('file-lines-limit', ['src/legacy/']))).toThrow(
      'nitpicker.config.json: "exceptions[0].paths" glob "src/legacy/" can never match: drop the trailing "/": write "src/legacy/**"',
    );
  });

  it('takes a bracketed route folder, whose brackets match themselves', () => {
    const config = liftOf('test-only-export', ['src/app/[id]/**']);
    const isExcepted = exceptionMatcher(validateConfig(config).exceptions);

    expect(isExcepted('test-only-export', 'src/app/[id]/page.tsx')).toBe(true);
    expect(isExcepted('test-only-export', 'src/app/i/page.tsx')).toBe(false);
  });

  it('lifts with a rule written as the finding prints it, in the matcher every rule calls', () => {
    const isExcepted = exceptionMatcher([
      { rule: 'structure/folder-files-limit', paths: ['src/big'], reason: 'Legacy' },
      { rule: 'test-runtime/slow-test', paths: ['tests/**'], reason: 'Legacy' },
    ]);

    expect(isExcepted('folder-files-limit', 'src/big')).toBe(true);
    expect(isExcepted('slow-test', 'tests/db.test.ts')).toBe(true);
    expect(isExcepted('file-lines-limit', 'src/big')).toBe(false);
  });

  it('lifts the file whose escaped path a message prints', () => {
    const printed: unknown = exceptionEntryText({
      rule: 'large-file',
      path: 'cfg/{a,b}/[id]/s*r.bin',
      function: undefined,
      glob: undefined,
      name: undefined,
      packages: undefined,
    });
    const isExcepted = exceptionMatcher([parseJson(textOf(printed))]);

    expect(isExcepted('large-file', 'cfg/{a,b}/[id]/s*r.bin')).toBe(true);
    expect(isExcepted('large-file', 'cfg/a/i/ser.bin')).toBe(false);
    expect(isExcepted('large-file', 'cfg/{a,b}/[id]/sxr.bin')).toBe(false);
  });

  it('leaves the path globs of an ESLint rule to ESLint, which reads character classes', () => {
    const config = { preset: 'typescript', ...liftOf('no-console', ['src/[ab]/**']) };

    expect(validateConfig(config)).toEqual(config);
  });
});
