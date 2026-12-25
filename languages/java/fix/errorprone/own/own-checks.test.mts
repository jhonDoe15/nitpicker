import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { LEFT_OUT_CHECKS, REVIEW_CHECKS, SAFE_CHECKS } from '../checks/error-prone-checks.mts';
import {
  OWN_CHECKS,
  OWN_CHECKS_DIRECTORY,
  ownChecksOf,
  ownRule,
  usesOwnChecks,
} from './own-checks.mts';

function safetyOf(name: string): string | undefined {
  return OWN_CHECKS.find(({ check }) => check === name)?.safety;
}

const SOURCES = path.join(OWN_CHECKS_DIRECTORY, 'nitpicker', 'fix');
const SERVICES = path.join(
  OWN_CHECKS_DIRECTORY,
  'META-INF',
  'services',
  'com.google.errorprone.bugpatterns.BugChecker',
);
const NAMES = OWN_CHECKS.map(({ check }) => check);

describe('the own fix checks', () => {
  it('have one Java class each, registered as Error Prone services', () => {
    const sources = readdirSync(SOURCES)
      .filter((name) => name.endsWith('.java'))
      .map((name) => ({
        className: name.replace(/\.java$/u, ''),
        text: readFileSync(path.join(SOURCES, name), 'utf8'),
      }))
      .filter(({ text }) => text.includes('@BugPattern('));
    const checks = sources.map(
      ({ className, text }) => /@BugPattern\(\s*name = "(\w+)"/u.exec(text)?.[1] ?? className,
    );
    const services = readFileSync(SERVICES, 'utf8').split('\n').filter(Boolean);

    expect(checks.toSorted()).toEqual(NAMES.toSorted());
    expect(services.toSorted()).toEqual(
      sources.map(({ className }) => `nitpicker.fix.${className}`).toSorted(),
    );
  });

  it('never reuse the name of a check of Error Prone', () => {
    const builtIn = new Set([...SAFE_CHECKS, ...REVIEW_CHECKS, ...LEFT_OUT_CHECKS]);

    expect(NAMES.filter((name) => builtIn.has(name))).toEqual([]);
  });

  it('are named after the rule they fix, which keeps the finding of PMD or Checkstyle', () => {
    expect(NAMES.map((name) => ownRule(name))).toEqual(
      OWN_CHECKS.map(({ check, tool }) => ({ tool, rule: check })),
    );
    expect(new Set(NAMES).size).toBe(NAMES.length);
  });

  it('split into safe and review checks', () => {
    expect([...ownChecksOf('safe'), ...ownChecksOf('review')].toSorted()).toEqual(NAMES.toSorted());
    expect(safetyOf('RetryInTest')).toBe('review');
    expect(safetyOf('LiteralsFirstInComparisons')).toBe('review');
    expect(safetyOf('SpringComposedMapping')).toBe('safe');
    expect(safetyOf('MissingOverride')).toBeUndefined();
  });

  it('are recognised among the checks of a patch run', () => {
    expect(usesOwnChecks(['MissingOverride', 'PreserveStackTrace'])).toBe(true);
    expect(usesOwnChecks(['MissingOverride'])).toBe(false);
  });
});

describe('ownRule', () => {
  it('refuses a check that nitpicker does not ship', () => {
    expect(() => ownRule('MissingOverride')).toThrow('MissingOverride is not an own check');
  });
});
