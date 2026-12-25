import { spawnSync } from 'node:child_process';
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { GRADLE_DIRECTORY, readPinnedTools } from '../../../catalog/java-build.mts';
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
    writeFileSync(path.join(root, 'build.gradle'), build(rulesets));

    const result = spawnSync(
      process.env['NITPICKER_GRADLE'] ?? 'gradle',
      ['--quiet', 'loadRules'],
      { cwd: root, encoding: 'utf8', timeout: 180_000 },
    );

    expect(shipped.map((file) => path.basename(file))).toContain('pmd-ruleset.xml');
    expect(result.error).toBeUndefined();
    expect(result.status, result.stderr).toBe(0);
    expect(pmdRulesNotRun(result.stderr).map(({ identity }) => identity)).toEqual([
      'rule-not-run:RefusedProbe',
    ]);
  }, 180_000);
});
