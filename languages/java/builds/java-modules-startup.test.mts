import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../core/diff/git/test-support/git-repository.mts';
import { readJavaFindings } from '../adapters/reporting/java-reports.mts';
import { findingsOf } from '../adapters/typed/java-values.mts';
import { readingFrom, reportBaseOf, writeModules } from '../adapters/test-support/report-base.mts';
import { readModuleFindings } from '../adapters/collect/module-report.mts';

/**
 * The startup fact through the report pipeline: it drops a startup-only collection only for a run
 * that holds the whole build, so a caller in a module the run left out cannot go unseen.
 */
const { temporaryRoot } = useGitFixtures();
const MAIN = 'src/main/java';
const HOOK = '@javax.annotation.PostConstruct';
const ALMANAC = `package quokka;
import java.util.*;
@org.springframework.stereotype.Service
public class Almanac {
  private static final Map<String, String> ENTRIES = new HashMap<>();
  private static final Set<String> BARRED = new HashSet<>();
  static { BARRED.add("a"); }
  ${HOOK} public void rewhirlEntries() {
    ENTRIES.put("k", "v");
  }
  public static boolean barred(String k) { return BARRED.contains(k) || ENTRIES.containsKey(k); }
}
`;
const ENTRIES = 'Map<String, String> ENTRIES';
const ENTRIES_LINE = ALMANAC.split('\n').findIndex((line) => line.includes(ENTRIES)) + 1;

/** The report files a module needs besides its PMD results, by name. */
function quietReports(pmd: readonly object[]): Readonly<Record<string, string>> {
  const sarif = (name: string, results: readonly object[]) =>
    JSON.stringify({ runs: [{ tool: { driver: { name, rules: [] } }, results }] });
  return {
    'pmd.sarif': sarif('PMD', pmd),
    'spotbugs.sarif': sarif('SpotBugs', []),
    'errorprone.json': '[]',
    'jacoco.xml': '<report name="quokka"></report>',
    'format.txt': '',
    'checkstyle.xml': '<checkstyle></checkstyle>',
    'structure.json': '[]',
    'classes.json': JSON.stringify({ files: {}, classes: [] }),
    'duplicates.json': JSON.stringify({ runs: [] }),
  };
}

/** A PMD MutableStaticCollection result on the line of the Almanac that holds the marker. */
function collectionResult(file: string, marker: string): object {
  const region = { startLine: ALMANAC.split('\n').findIndex((line) => line.includes(marker)) + 1 };
  return {
    ruleId: 'MutableStaticCollection',
    message: { text: 'static collection' },
    locations: [{ physicalLocation: { artifactLocation: { uri: `file://${file}` }, region } }],
  };
}

function collectionLines(findings: unknown): string[] {
  return findingsOf(findings)
    .filter(({ rule }) => rule === 'MutableStaticCollection')
    .map(({ path: file, location }) => `${file}:${String(location?.line)}`);
}

/** The collection findings of a one-project Gradle run, with or without a Kotlin caller. */
function gradleRun(kotlin: string | undefined, completeBuild: boolean): string[] {
  const root = temporaryRoot('startup-pipeline-');
  const reports = writeModules(root);
  const java = `${MAIN}/quokka/Almanac.java`;
  writeFiles(root, {
    [java]: ALMANAC,
    ...(kotlin === undefined ? {} : { 'src/main/kotlin/quokka/Steward.kt': kotlin }),
  });
  const results = [ENTRIES, 'Set<String> BARRED'].map((marker) =>
    collectionResult(path.join(root, java), marker),
  );
  writeFiles(reports, {
    ...quietReports(results),
    'manifest.json': JSON.stringify({
      sourceRoots: [MAIN],
      kotlinSourceRoots: ['src/main/kotlin'],
    }),
  });
  writeFiles(reportBaseOf(root), { 'duplicates.json': JSON.stringify({ runs: [] }) });
  const read = readingFrom(readJavaFindings)(root, { quick: true, completeBuild });
  return collectionLines(read.findings);
}

/**
 * The collection findings of a Maven reactor read as a whole build or not. The Almanac sits in
 * `home` (the reactor root when empty) and `web` holds the given Porter.
 */
function mavenRun(web: string, { home, completeBuild }: { home: string; completeBuild: boolean }) {
  const root = temporaryRoot('startup-reactor-');
  const java = path.posix.join(home, MAIN, 'quokka/Almanac.java');
  writeFiles(root, {
    [java]: ALMANAC,
    [`web/${MAIN}/quokka/Porter.java`]: web,
    'target/nitpicker/duplicates.json': JSON.stringify({ runs: [] }),
  });
  const manifest = JSON.stringify({ build: 'maven', sourceRoots: [MAIN], testSourceRoots: [] });
  for (const [module, pmd] of [
    [home, [collectionResult(path.join(root, java), ENTRIES)]],
    ['web', []],
  ] as const) {
    writeFiles(path.join(root, module, 'target/nitpicker'), {
      ...quietReports(pmd),
      'manifest.json': manifest,
      'jdeps.txt': '',
      'jdeps-classes.txt': '',
    });
  }
  const modules = [home, 'web'].map((module) => path.join(root, module));
  const options = { reportDirectory: 'target/nitpicker', quick: true, completeBuild };
  return collectionLines(readModuleFindings(root, modules, options));
}

describe('the startup fact in the report pipeline', () => {
  const steward =
    'package quokka\nclass Steward(val a: Almanac) { fun h() = a.rewhirlEntries() }\n';
  const ownLine = `${MAIN}/quokka/Almanac.java:${String(ENTRIES_LINE)}`;

  it('drops for a whole one-project build, reading the Kotlin roots of the manifest', () => {
    expect(gradleRun(undefined, true)).toEqual([]);
    expect(gradleRun(steward, true)).toEqual([ownLine]);
  });

  it('drops nothing for a run not known to hold the whole build', () => {
    const barred = ALMANAC.split('\n').findIndex((line) => line.includes('Set<String> BARRED')) + 1;

    expect(gradleRun(undefined, false)).toEqual([
      ownLine,
      `${MAIN}/quokka/Almanac.java:${String(barred)}`,
    ]);
  });

  it('reads every module of a whole Maven reactor, and nothing of a partial one', () => {
    const quiet = 'package quokka;\nclass Porter { }\n';
    const calls = 'package quokka;\nclass Porter { void h(Almanac a) { a.rewhirlEntries(); } }\n';
    const builds = 'package quokka;\nclass Porter { Object o = new Almanac(); }\n';
    const whole = { home: 'core', completeBuild: true };
    const finding = `core/${ownLine}`;

    expect(mavenRun(quiet, whole)).toEqual([]);
    expect(mavenRun(calls, whole)).toEqual([finding]);
    expect(mavenRun(builds, whole)).toEqual([finding]);
    expect(mavenRun(quiet, { ...whole, completeBuild: false })).toEqual([finding]);
  });

  it('finds the sources of a reactor module that sits at the reactor root', () => {
    const quiet = 'package quokka;\nclass Porter { }\n';

    expect(mavenRun(quiet, { home: '', completeBuild: true })).toEqual([]);
    expect(mavenRun(quiet, { home: '', completeBuild: false })).toEqual([ownLine]);
  });
});
