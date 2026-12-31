import { spawnSync, type SpawnSyncReturns } from 'node:child_process';
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { GRADLE_DIRECTORY, readPinnedTools } from '../../../catalog/java-build.mts';
import { surelyLoads } from '../../../builds/rulesets/engine/load/sure/surely-loads.mts';
import { propertyTable } from '../../../builds/rulesets/engine/load/sure/property-table.mts';
import { pmdSafeRulesets } from '../../../builds/rulesets/engine/safe/pmd-safe.mts';
import { pmdRulesNotRun } from '../../reporting/sarif/processing/load/pmd-rules-not-run.mts';

const REFUSED = `<?xml version="1.0"?>
<ruleset name="refused" xmlns="http://pmd.sourceforge.net/ruleset/2.0.0">
  <description>A rule PMD refuses, so the check is known to see one.</description>
  <rule name="RefusedProbe" language="java" message="refused"
      class="net.sourceforge.pmd.lang.rule.xpath.XPathRule">
    <priority>3</priority>
    <properties><property name="xpath" value="//ClassDeclaration["/></properties>
  </rule>
</ruleset>`;

function shippedRulesets(): string[] {
  return [GRADLE_DIRECTORY, path.join(GRADLE_DIRECTORY, 'rules')].flatMap((folder) =>
    readdirSync(folder)
      .filter((name) => name.endsWith('.xml'))
      .map((name) => path.join(folder, name))
      .filter((file) => readFileSync(file, 'utf8').includes('<ruleset')),
  );
}

function build(rulesets: readonly string[]): string {
  const version = String(readPinnedTools()['pmd']);
  return `repositories { mavenCentral() }
configurations { probe }
dependencies {
  probe 'net.sourceforge.pmd:pmd-java:${version}'
  probe 'net.sourceforge.pmd:pmd-cli:${version}'
}
tasks.register('loadRules', JavaExec) {
  classpath = configurations.probe
  mainClass = 'net.sourceforge.pmd.cli.PmdCli'
  args 'check', '--no-cache', '--no-progress', '--file-list', 'no-files.txt',
    '--rulesets', ${JSON.stringify(rulesets.join(','))}
  ignoreExitValue = true
}
`;
}

const XPATH_RULE = 'net.sourceforge.pmd.lang.rule.xpath.XPathRule';
const OWN_PROPERTIES = `<property name="text" type="String" description="d" value="a"/>
<property name="limit" type="Integer" description="d" value="3"/>
<property name="isOn" type="Boolean" description="d" value="true"/>`;
const SAMPLES: Readonly<Record<string, string>> = { any: 'true', pattern: '^(?:[a-z]+|b)$' };

const SUPPRESSIONS = [
  ['violationSuppressRegex', 'pattern'],
  ['violationSuppressXPath', 'any'],
] as const;

function sampleOf(kind: string): string {
  return SAMPLES[kind] ?? kind.split(/\.\.|\|/u).at(-1) ?? '';
}

function everyProperty(): string {
  const rules = Object.entries(propertyTable().rules).map(([name, { category, properties }]) => {
    const values = [...SUPPRESSIONS, ...Object.entries(properties)].map(
      ([property, kind]) => `<property name="${property}" value="${sampleOf(kind)}"/>`,
    );
    return `<rule ref="category/java/${category}.xml/${name}"><properties>${values.join('')}</properties></rule>`;
  });
  return `<ruleset name="every">${rules.join('')}</ruleset>`;
}

function everyQuery(): string {
  const file = '../../../builds/rulesets/engine/load/sure/own/sure-queries.json';
  const queries: readonly string[] = JSON.parse(
    readFileSync(new URL(file, import.meta.url), 'utf8'),
  );
  const rules = queries.map(
    (query, index) => `<rule name="Own${index}" language="java" class="${XPATH_RULE}" message="{0}">
<example>if (a) { b(); }</example><properties>${OWN_PROPERTIES}
<property name="xpath"><value><![CDATA[${query}]]></value></property></properties></rule>`,
  );
  return `<ruleset name="own"><description>Our rules</description>${rules.join('')}</ruleset>`;
}

function loadRules(root: string, rulesets: readonly string[]): SpawnSyncReturns<string> {
  writeFileSync(path.join(root, 'build.gradle'), build(rulesets));
  return spawnSync(process.env['NITPICKER_GRADLE'] ?? 'gradle', ['--quiet', 'loadRules'], {
    cwd: root,
    encoding: 'utf8',
    timeout: 180_000,
  });
}

describe.skipIf(process.env['NITPICKER_JAVA_E2E'] !== '1')('shipped Java rules', () => {
  const projectWith = useTempProjects('nitpicker-pmd-load-');

  it('all load in PMD', () => {
    const root = projectWith({
      'settings.gradle': '',
      'no-files.txt': '',
      'refused.xml': REFUSED,
    });
    const shipped = shippedRulesets();
    const rulesets = pmdSafeRulesets([...shipped, path.join(root, 'refused.xml')], root);

    const result = loadRules(root, rulesets);

    expect(shipped.map((file) => path.basename(file))).toContain('pmd-ruleset.xml');
    expect(result.error).toBeUndefined();
    expect(result.status, result.stderr).toBe(0);
    expect(pmdRulesNotRun(result.stderr).map(({ identity }) => identity)).toEqual([
      'rule-not-run:RefusedProbe',
    ]);
  }, 180_000);

  it.each([
    ['PMD rules with every property set', everyProperty],
    ['queries of a project', everyQuery],
  ])(
    'load in PMD when the load check is sure of them: %s',
    (_, written) => {
      const root = projectWith({
        'settings.gradle': '',
        'no-files.txt': '',
        'every.xml': written(),
      });
      const every = path.join(root, 'every.xml');
      const version = String(readPinnedTools()['pmd']);
      const result = loadRules(root, [every]);

      expect(surelyLoads([`pmd-core-${version}.jar`, `pmd-java-${version}.jar`], [every])).toBe(
        true,
      );
      expect(result.status, result.stderr).toBe(0);
    },
    180_000,
  );
});
