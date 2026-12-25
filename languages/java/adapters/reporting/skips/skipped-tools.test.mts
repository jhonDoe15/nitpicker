import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { findingsOf } from '../../typed/java-values.mts';
import {
  CHECKSTYLE_SKIPPED,
  DETEKT_CRASHED,
  ERROR_PRONE_SKIPPED,
  FORMAT_SKIPPED,
  STRUCTURE_SKIPPED,
  skippedFiles,
  skippedToolFindings,
} from './skipped-tools.mts';

describe('the tools a build skipped for want of a JDK', () => {
  let reportRoot: string;
  beforeEach(() => {
    reportRoot = mkdtempSync(path.join(tmpdir(), 'nitpicker-skips-'));
  });
  afterEach(() => {
    rmSync(reportRoot, { recursive: true, force: true });
  });
  function skip(file: string, reason: string): void {
    writeFileSync(path.join(reportRoot, file), `${reason}\n`);
  }

  it('report nothing when every tool ran', () => {
    expect(skippedToolFindings({ reportRoot, javaStyle: 'google' })).toEqual([]);
    expect(skippedFiles(reportRoot)).toEqual(new Set());
  });

  it('is one tool error for each skipped tool, naming the module and the reason', () => {
    skip(ERROR_PRONE_SKIPPED, 'Error Prone needs JDK 21 or newer. Install one');
    skip(FORMAT_SKIPPED, 'no JDK 21');
    skip(CHECKSTYLE_SKIPPED, 'no JDK 21 for Checkstyle');

    const findings = findingsOf(
      skippedToolFindings({ reportRoot, javaStyle: 'google', moduleDir: 'core' }),
    );

    expect(
      findings.map(({ tool, rule, classification, message }) => [
        tool,
        rule,
        classification,
        message,
      ]),
    ).toEqual([
      [
        'errorprone',
        'tool-skipped',
        'tool-error',
        'Error Prone did not run in module core: Error Prone needs JDK 21 or newer. Install one.',
      ],
      [
        'google-java-format',
        'tool-skipped',
        'tool-error',
        'google-java-format did not run in module core: no JDK 21.',
      ],
      [
        'checkstyle',
        'tool-skipped',
        'tool-error',
        'Checkstyle did not run in module core: no JDK 21 for Checkstyle.',
      ],
    ]);
    expect(skippedFiles(reportRoot)).toEqual(
      new Set([ERROR_PRONE_SKIPPED, FORMAT_SKIPPED, CHECKSTYLE_SKIPPED]),
    );
  });

  it('skips the structure metrics and CRAP together, which needs them', () => {
    skip(STRUCTURE_SKIPPED, 'needs JDK 25');

    expect(
      findingsOf(skippedToolFindings({ reportRoot, javaStyle: 'google' })).map(({ tool }) => tool),
    ).toEqual(['structure', 'crap']);
  });

  it('reports a crashed detekt rule as a tool error that leaves the findings to be compared', () => {
    skip(DETEKT_CRASHED, "detekt's IgnoredReturnValue rule crashed on A.kt, so it was left out");

    expect(
      findingsOf(skippedToolFindings({ reportRoot, javaStyle: 'google', moduleDir: 'core' })).map(
        ({ tool, rule, classification, message }) => [tool, rule, classification, message],
      ),
    ).toEqual([
      [
        'detekt',
        'rule-crashed',
        'tool-error',
        "In module core, detekt's IgnoredReturnValue rule crashed on A.kt, so it was left out; " +
          'every other detekt rule ran.',
      ],
    ]);
    expect(skippedFiles(reportRoot)).toEqual(new Set());
  });
});
