import { describe, expect, it } from 'vitest';
import {
  excludedFile,
  optionReaders,
  quietInGeneratedCode,
  unsupportedOption,
} from './project-options.mts';

function flags(...values: readonly string[]): string[] {
  return values.map((value) => `--errorprone-flag=${value}`);
}

describe('unsupportedOption', () => {
  it('follows check levels, global flags, excluded paths, generated code and known -XepOpt options', () => {
    const head = flags(
      '-Xep:SystemOut',
      '-Xep:FallThrough:OFF',
      '-XepAllDisabledChecksAsWarnings',
      '-XepDisableWarningsInGeneratedCode',
      '-XepIgnoreUnknownCheckNames',
      '-XepExcludedPaths:.*/(?:build|target)/generated[^/]*/.*\\.java',
      '-XepOpt:NullAway:AnnotatedPackages=demo',
      '-XepOpt:Javadoc:customBlockTags=apiNote',
    );

    expect(unsupportedOption(head)).toBeUndefined();
  });

  it.each([
    '-XepExcludedPaths:(?i).*/gen/.*',
    '-XepExcludedPaths:.*\\Q.java\\E',
    '-XepExcludedPaths:a++',
    '-XepExcludedPaths:.*/my dir/.*',
    '-XepOpt:constructor=1',
    '-XepOpt:Made:Up=1',
    '-Xep:SystemOut:LOUD',
    '-Xep:A:B:OFF',
    '-XepPatchChecks:MissingOverride',
    '-XepCompilingPubliclyVisibleCode',
  ])('names %s', (flag) => {
    expect(unsupportedOption(flags('-Xep:SystemOut:WARN', flag))).toBe(flag);
  });
});

describe('optionReaders', () => {
  it('names the checks that read the options, through shared helpers too', () => {
    const readers = optionReaders(
      flags('-XepOpt:Javadoc:customInlineTags', '-XepOpt:NullAway:CastToNonNullMethod=x'),
    );

    expect([...readers].toSorted()).toStrictEqual([
      'InvalidBlockTag',
      'InvalidInlineTag',
      'JSpecifyUnrecognizedAnnotationLocation',
      'NullAway',
      'RequireExplicitNullMarking',
    ]);
  });
});

describe('excludedFile', () => {
  it('matches the whole absolute path, the last pattern alone unless the runner joins them', () => {
    const head = flags('-XepExcludedPaths:.*/a/.*', '-XepExcludedPaths:.*/b/.*');
    const excluded = excludedFile(head);
    const joined = excludedFile(['-s', '/gen', ...head]);

    expect([excluded('/p/a/A.java'), excluded('/p/b/B.java'), excluded('b/B.java')]).toStrictEqual([
      false,
      true,
      true,
    ]);
    expect([joined('/p/a/A.java'), joined('/p/b/B.java'), joined('/p/c/C.java')]).toStrictEqual([
      true,
      true,
      false,
    ]);
    expect(excludedFile([])('/p/a/A.java')).toBe(false);
  });
});

describe('quietInGeneratedCode', () => {
  it('lists the checks at error level only when generated code is quiet', () => {
    const levels = new Map([
      ['SystemOut', 'WARNING' as const],
      ['FallThrough', 'SUGGESTION' as const],
      ['UnicodeDirectionalityCharacters', 'ERROR' as const],
      ['DeadException', 'ERROR' as const],
    ]);
    const checks = ['SystemOut', 'FallThrough', 'UnicodeDirectionalityCharacters'];

    expect(quietInGeneratedCode(flags('-XepDisableWarningsInGeneratedCode'), checks, levels)).toBe(
      'UnicodeDirectionalityCharacters',
    );
    expect(
      quietInGeneratedCode(flags('-XepDisableWarningsInGeneratedCode'), ['SystemOut'], levels),
    ).toBe('');
    expect(quietInGeneratedCode([], checks, levels)).toBeUndefined();
  });
});

describe('options the engine cannot follow', () => {
  it('include an excluded path that is no pattern at all, which then excludes nothing', () => {
    const head = flags('-XepExcludedPaths:(', '-XepOpt:Unknown:Option=1');

    expect(unsupportedOption(head)).toBe('-XepExcludedPaths:(');
    expect(excludedFile(head)('/p/src/A.java')).toBe(false);
    expect([...optionReaders(head)]).toEqual([]);
  });
});
