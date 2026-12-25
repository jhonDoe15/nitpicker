import type { JavaFinding } from '../../typed/java-values.mts';
import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import {
  FORMAT_FILES,
  REFUTED_FORMATTER_RULE,
  withoutRefutedFormat,
} from './refuted-formatter.mts';

const tree = scratchTrees('nitpicker-refuted-');

function moduleChecking(files: string | undefined): { reportRoot: string } {
  return { reportRoot: tree(files === undefined ? {} : { [FORMAT_FILES]: files }) };
}

function formatFindings(tool: string, count: number): JavaFinding[] {
  return Array.from({ length: count }, (_, index) => ({
    tool,
    rule: 'format',
    path: `src/main/java/C${String(index)}.java`,
  }));
}

const OTHER = { tool: 'pmd', rule: 'UnusedLocalVariable', path: 'src/main/java/A.java' };
const PALANTIR = 'palantir-java-format';

function rulesOf(findings: readonly unknown[]): unknown[] {
  return findings.map((finding) => fieldOf(finding, 'rule'));
}

describe('withoutRefutedFormat', () => {
  const voted = { javaStyle: 'palantir', javaStyleVoted: true };

  it('drops the format findings of a voted formatter that most checked files fail', () => {
    const findings = [OTHER, ...formatFindings(PALANTIR, 219)];
    const kept = withoutRefutedFormat([() => findings], {
      modules: [moduleChecking('272')],
      options: voted,
    });

    expect(rulesOf(kept)).toEqual(['UnusedLocalVariable', REFUTED_FORMATTER_RULE]);
    expect(kept[1]).toEqual({
      tool: PALANTIR,
      rule: REFUTED_FORMATTER_RULE,
      path: '.',
      identity: REFUTED_FORMATTER_RULE,
      classification: 'descriptive',
      message:
        'palantir-java-format was chosen from the files\' layout, not from the build, but 219 of 272 checked Java files are not formatted with it, so the project does not follow it and its format and processing-error findings are dropped. Pin "conventions.java.formatter" to check it anyway, or to "none" to stop this note.',
    });
  });

  it('counts the checked files of every module together', () => {
    const half = formatFindings(PALANTIR, 5);
    const findings = formatFindings(PALANTIR, 6);

    expect(
      withoutRefutedFormat([() => half.slice(0, 3), () => half.slice(3)], {
        modules: [moduleChecking('5'), moduleChecking('5')],
        options: voted,
      }),
    ).toEqual(half);
    expect(
      rulesOf(
        withoutRefutedFormat([() => findings], {
          modules: [moduleChecking('5'), moduleChecking('5')],
          options: voted,
        }),
      ),
    ).toEqual([REFUTED_FORMATTER_RULE]);
  });

  it('drops the processing errors of the dropped formatter too, and counts files once', () => {
    const error = { tool: PALANTIR, rule: 'processing-error', path: 'src/main/java/C0.java' };
    const findings = [...formatFindings(PALANTIR, 3), ...formatFindings(PALANTIR, 3), error];

    expect(
      rulesOf(
        withoutRefutedFormat([() => findings], { modules: [moduleChecking('4')], options: voted }),
      ),
    ).toEqual([REFUTED_FORMATTER_RULE]);
    expect(
      withoutRefutedFormat([() => findings], { modules: [moduleChecking('6')], options: voted }),
    ).toEqual(findings);
  });

  it('leaves the decision to the reactor for one module of a Maven build', () => {
    const findings = formatFindings(PALANTIR, 10);

    expect(
      withoutRefutedFormat([() => findings], {
        modules: [moduleChecking('10')],
        options: { ...voted, reactorFormat: true },
      }),
    ).toEqual(findings);
  });

  it('keeps the findings when half or fewer of the checked files fail', () => {
    const findings = formatFindings(PALANTIR, 5);

    expect(
      withoutRefutedFormat([() => findings], { modules: [moduleChecking('10')], options: voted }),
    ).toEqual(findings);
  });

  it('keeps the findings of a declared or pinned formatter however many files fail', () => {
    const findings = formatFindings(PALANTIR, 10);

    expect(
      withoutRefutedFormat([() => findings], {
        modules: [moduleChecking('10')],
        options: { javaStyle: 'palantir' },
      }),
    ).toEqual(findings);
  });

  it('keeps the findings when no module recorded how many files it checked', () => {
    const findings = formatFindings(PALANTIR, 10);

    expect(
      withoutRefutedFormat([() => findings], {
        modules: [moduleChecking(undefined)],
        options: voted,
      }),
    ).toEqual(findings);
  });

  it('only counts the findings of the chosen formatter', () => {
    const findings = [...formatFindings('google-java-format', 8), ...formatFindings(PALANTIR, 2)];

    expect(
      withoutRefutedFormat([() => findings], { modules: [moduleChecking('10')], options: voted }),
    ).toEqual(findings);
    expect(
      rulesOf(
        withoutRefutedFormat([() => findings], {
          modules: [moduleChecking('10')],
          options: { javaStyle: 'aosp', javaStyleVoted: true },
        }),
      ).filter((rule) => rule !== 'format'),
    ).toEqual([REFUTED_FORMATTER_RULE]);
  });

  it('judges a voted style it does not know by the Google formatter', () => {
    const findings = formatFindings('google-java-format', 8);

    expect(
      rulesOf(
        withoutRefutedFormat([() => findings], {
          modules: [moduleChecking('10')],
          options: { javaStyle: 'unknown', javaStyleVoted: true },
        }),
      ),
    ).toEqual([REFUTED_FORMATTER_RULE]);
  });
});
