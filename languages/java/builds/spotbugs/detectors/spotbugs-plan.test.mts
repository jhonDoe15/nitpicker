import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { spotbugsPlanIn, engineWriting, type Started } from '../../test-support/engine-writing.mts';
import {
  SPOTBUGS_ENGINE_SARIF,
  spotbugsOnEngine,
  type SpotbugsEnginePlan,
} from '../spotbugs-engine.mts';
import { omittedDetectorNames } from './spotbugs-detectors.mts';
import { detectorsLeft, SILENT_PASSES, SPOTBUGS_PLAN, SPOTBUGS_SARIF } from './spotbugs-plan.mts';
import { ON_ENGINE } from '../spotbugs-patterns.mts';
import {
  DROPPED_EXCLUDE_FILE,
  EXCLUDE_FILE,
  FILTERED_DETECTORS,
  spotbugsArgumentsFor,
  spotbugsDroppedArguments,
} from './spotbugs-detectors.mts';
import { DROPPED_DETECTORS, DROPPED_PATTERNS, FILTERED_PATTERNS } from './spotbugs-dropped.mts';

const projectWith = useTempProjects('nitpicker-spotbugs-plan-');
const ENGINE = { NITPICKER_ENGINE: process.execPath };
const MOVED = { ...ENGINE, NITPICKER_SPOTBUGS_DETECTORS: 'ConstructorThrow' };

function planIn(): SpotbugsEnginePlan {
  return spotbugsPlanIn(projectWith({}));
}

const DROPPED = Object.keys(DROPPED_DETECTORS).join(',');
const ALWAYS = `${DROPPED},${Object.keys(FILTERED_DETECTORS).join(',')}`;
const reportOf = (plan: SpotbugsEnginePlan): string => path.join(plan.reportDir, SPOTBUGS_SARIF);

describe('the SpotBugs plan', () => {
  it('lists every detector a default run enables once', () => {
    expect(SPOTBUGS_PLAN).toHaveLength(283);
    expect(new Set(SPOTBUGS_PLAN).size).toBe(283);
  });

  it('starts no SpotBugs when the engine covers every enabled detector', () => {
    const plan = planIn();

    const added = spotbugsOnEngine(plan, MOVED, { run: engineWriting({ findings: [] }) });

    expect(added).toStrictEqual([]);
    expect(JSON.parse(readFileSync(reportOf(plan), 'utf8'))).toStrictEqual({
      version: '2.1.0',
      runs: [{ tool: { driver: { name: 'SpotBugs', rules: [] } }, results: [] }],
    });
    expect(existsSync(path.join(plan.reportDir, SPOTBUGS_ENGINE_SARIF))).toBe(true);
  });

  it('starts no SpotBugs when only a silent early pass is left beside the covered detectors', () => {
    const plan = planIn();
    const environment = {
      ...ENGINE,
      NITPICKER_SPOTBUGS_DETECTORS: 'ConstructorThrow,FieldItemSummary',
    };

    const added = spotbugsOnEngine(plan, environment, { run: engineWriting({ findings: [] }) });

    expect(added).toStrictEqual([]);
    expect(JSON.parse(readFileSync(reportOf(plan), 'utf8'))).toStrictEqual({
      version: '2.1.0',
      runs: [{ tool: { driver: { name: 'SpotBugs', rules: [] } }, results: [] }],
    });
  });

  it('leaves SpotBugs the detectors the engine has not taken over', () => {
    const plan = planIn();
    const environment = {
      ...ENGINE,
      NITPICKER_SPOTBUGS_DETECTORS: 'ConstructorThrow,FindNullDeref',
    };

    const added = spotbugsOnEngine(plan, environment, { run: engineWriting({ findings: [] }) });

    expect(added[0]).toBe('-omitVisitors');
    expect(existsSync(reportOf(plan))).toBe(false);
  });

  it('keeps FindRefComparison on SpotBugs until its equals-call patterns are on the engine too', () => {
    const later = [
      'RC_REF_COMPARISON_BAD_PRACTICE',
      'EC_UNRELATED_TYPES',
      'EC_UNRELATED_CLASS_AND_INTERFACE',
    ];
    const rest = ['EC_UNRELATED_INTERFACES', 'EC_ARRAY_AND_NONARRAY', 'EC_BAD_ARRAY_COMPARE'];
    const ported = [...ON_ENGINE, ...later, ...rest, 'EC_INCOMPATIBLE_ARRAY_COMPARE', 'DMI_DOH'];

    expect(omittedDetectorNames(ON_ENGINE).includes('FindRefComparison')).toBe(false);
    expect(omittedDetectorNames(ported).includes('FindRefComparison')).toBe(true);
  });

  it('leaves SpotBugs the default plan, which still has detectors off the engine', () => {
    const plan = planIn();

    const added = spotbugsOnEngine(plan, ENGINE, { run: engineWriting({ findings: [] }) });

    expect(added[0]).toBe('-omitVisitors');
    expect(existsSync(reportOf(plan))).toBe(false);
  });

  it('runs SpotBugs on everything but the deliberate drops when the engine fails', () => {
    const plan = planIn();

    const added = spotbugsOnEngine(plan, MOVED, {
      run: () => ({ status: 3, stdout: '', stderr: 'broken' }),
      log: { write: () => undefined },
    });

    expect(added).toStrictEqual(spotbugsDroppedArguments(plan.reportDir));
    expect(existsSync(reportOf(plan))).toBe(false);
  });

  it('starts no engine for a plan without sources and drops a stale report', () => {
    const plan = { ...planIn(), sources: [] };
    const stale = path.join(plan.reportDir, SPOTBUGS_ENGINE_SARIF);
    writeFileSync(stale, '{}');
    const started: Started[] = [];

    const added = spotbugsOnEngine(plan, MOVED, { run: engineWriting({ findings: [] }, started) });

    expect(added).toStrictEqual([]);
    expect(started).toStrictEqual([]);
    expect(existsSync(stale)).toBe(false);
  });

  it('starts no engine when the JDK has no jmods', () => {
    const plan = planIn();
    const started: Started[] = [];

    const added = spotbugsOnEngine(
      { ...plan, javaHome: path.join(plan.reportDir, 'none') },
      MOVED,
      {
        run: engineWriting({ findings: [] }, started),
      },
    );

    expect(added).toStrictEqual([]);
    expect(started).toStrictEqual([]);
    expect(existsSync(reportOf(plan))).toBe(false);
  });
});

describe('the detectors SpotBugs leaves out', () => {
  it('leaves out the FindSecBugs LDAP injection detector once the engine reports its only pattern', () => {
    const { reportDir } = planIn();

    expect(spotbugsArgumentsFor(reportDir, ['LDAP_INJECTION'])).toStrictEqual([
      '-omitVisitors',
      `LdapInjectionDetector,${ALWAYS}`,
      '-exclude',
      path.join(reportDir, EXCLUDE_FILE),
    ]);
  });

  it('counts as covered exactly the patterns the exclude filter of every run drops', () => {
    const filter = readFileSync(
      new URL('../../../gradle/security/exclude.xml', import.meta.url),
      'utf8',
    );
    const filtered = [...filter.matchAll(/pattern="([^"]+)"/gu)].flatMap(([, names]) =>
      String(names).split(','),
    );

    expect(FILTERED_PATTERNS).toStrictEqual(filtered);
  });

  it('filters out the rows that suppressions of omitted detectors turn into', () => {
    const { reportDir } = planIn();

    spotbugsArgumentsFor(reportDir, ['PA_PUBLIC_PRIMITIVE_ATTRIBUTE']);
    const filter = readFileSync(path.join(reportDir, EXCLUDE_FILE), 'utf8');

    expect(filter).toBe(
      [
        '<?xml version="1.0" encoding="UTF-8"?>',
        '<FindBugsFilter>',
        '  <Match>',
        '    <Bug pattern="PA_PUBLIC_PRIMITIVE_ATTRIBUTE,UUF_UNUSED_FIELD,UUF_UNUSED_PUBLIC_OR_PROTECTED_FIELD,US_USELESS_SUPPRESSION_ON_CLASS,US_USELESS_SUPPRESSION_ON_FIELD,US_USELESS_SUPPRESSION_ON_METHOD,US_USELESS_SUPPRESSION_ON_METHOD_PARAMETER,US_USELESS_SUPPRESSION_ON_PACKAGE"/>',
        '  </Match>',
        '</FindBugsFilter>',
        '',
      ].join('\n'),
    );
  });

  it('never runs the dropped detectors nor those whose every pattern the exclude filter drops', () => {
    const { reportDir } = planIn();

    const added = spotbugsArgumentsFor(reportDir, []);

    expect(added).toStrictEqual([
      '-omitVisitors',
      `${DROPPED},CookieReadDetector,JaxRsEndpointDetector,JaxWsEndpointDetector,ServletEndpointDetector,SpringCsrfProtectionDisabledDetector,SpringCsrfUnrestrictedRequestMappingDetector,SpringMvcEndpointDetector,Struts2EndpointDetector`,
      '-exclude',
      path.join(reportDir, EXCLUDE_FILE),
    ]);
    expect(readFileSync(path.join(reportDir, EXCLUDE_FILE), 'utf8')).toBe(
      [
        '<?xml version="1.0" encoding="UTF-8"?>',
        '<FindBugsFilter>',
        '  <Match>',
        `    <Bug pattern="${DROPPED_PATTERNS.join(',')}"/>`,
        '  </Match>',
        '</FindBugsFilter>',
        '',
      ].join('\n'),
    );
  });

  it('drops the same detectors and patterns in a run that replaces a failed engine', () => {
    const { reportDir } = planIn();
    const patternsOf = (file: string): string[] =>
      [...readFileSync(file, 'utf8').matchAll(/pattern="([^"]+)"/gu)].flatMap(([, names]) =>
        String(names).split(','),
      );

    const beside = spotbugsArgumentsFor(reportDir, ON_ENGINE);
    const fallback = spotbugsDroppedArguments(reportDir);
    const omittedBeside = String(beside[1]).split(',');
    const omittedFallback = String(fallback[1]).split(',');

    expect(omittedFallback).toStrictEqual(ALWAYS.split(','));
    expect(omittedFallback.filter((name) => !omittedBeside.includes(name))).toStrictEqual([]);
    expect(fallback[3]).toBe(path.join(reportDir, DROPPED_EXCLUDE_FILE));
    expect(patternsOf(String(fallback[3]))).toStrictEqual(DROPPED_PATTERNS);
    expect(
      DROPPED_PATTERNS.filter((pattern) => !patternsOf(String(beside[3])).includes(pattern)),
    ).toStrictEqual([]);
    expect(ON_ENGINE.filter((pattern) => DROPPED_PATTERNS.includes(pattern))).toStrictEqual([]);
  });

  it('keeps the drops of a failed engine when the failure clears the run beside it', () => {
    const plan = planIn();
    const fallback = spotbugsDroppedArguments(plan.reportDir);

    spotbugsOnEngine(plan, MOVED, {
      run: () => ({ status: 3, stdout: '', stderr: 'broken' }),
      log: { write: () => undefined },
    });

    expect(existsSync(String(fallback[3]))).toBe(true);
    expect(existsSync(path.join(plan.reportDir, EXCLUDE_FILE))).toBe(false);
  });

  it('leaves SpotBugs the detectors the ledger lists, in plan order', () => {
    const ledger = readFileSync(new URL('spotbugs-left.json', import.meta.url), 'utf8');

    expect(detectorsLeft(ON_ENGINE, {})).toStrictEqual(JSON.parse(ledger));
  });

  it('keeps every dropped detector in the default plan', () => {
    expect(
      Object.keys(DROPPED_DETECTORS).filter((name) => !SPOTBUGS_PLAN.includes(name)),
    ).toStrictEqual([]);
  });

  it('keeps every detector the exclude filter silences in the default plan', () => {
    expect(
      Object.keys(FILTERED_DETECTORS).filter((name) => !SPOTBUGS_PLAN.includes(name)),
    ).toStrictEqual([]);
  });

  it('keeps every silent early pass in the default plan', () => {
    expect(SILENT_PASSES.filter((name) => !SPOTBUGS_PLAN.includes(name))).toStrictEqual([]);
  });

  it('never omits a silent early pass while SpotBugs runs', () => {
    const { reportDir } = planIn();

    const omitted = String(spotbugsArgumentsFor(reportDir, ON_ENGINE)[1]).split(',');

    expect(omitted.filter((name) => SILENT_PASSES.includes(name))).toStrictEqual([]);
  });
});

describe('the patterns the engine reports', () => {
  it('include every pattern nitpicker hands it, so --spotbugs-only names no unknown pattern', () => {
    const listed = readFileSync(
      new URL('../../../../../engine/src/java/spotbugs/patterns.txt', import.meta.url),
      'utf8',
    ).split('\n');

    expect(ON_ENGINE.filter((pattern) => !listed.includes(pattern))).toStrictEqual([]);
  });
});
