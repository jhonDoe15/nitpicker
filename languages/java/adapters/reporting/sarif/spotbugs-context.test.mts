import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { findingsOf } from '../../typed/java-values.mts';
import { sarifFindings } from './sarif-reports.mts';

const projectWith = useTempProjects('nitpicker-spotbugs-context-');
const THROW = 'CT_CONSTRUCTOR_THROW';

type Site = readonly [string, string, string];

function reported(uri: string, source: string, sites: readonly Site[]): string[] {
  const results = sites.map(([ruleId, first, second], index) => ({
    ruleId,
    message: { text: second, arguments: [first, second] },
    locations: [
      { physicalLocation: { artifactLocation: { uri }, region: { startLine: index + 1 } } },
    ],
  }));
  const run = { tool: { driver: { name: 'SpotBugs', rules: [] } }, results };
  const projectRoot = projectWith({
    [uri]: source,
    'pmd.sarif': '',
    'spotbugs.sarif': JSON.stringify({ version: '2.1.0', runs: [run] }),
  });
  const findings = sarifFindings({
    projectRoot,
    reportRoot: projectRoot,
    roots: [projectRoot],
    sourceRoots: ['src'],
    allSourceRoots: ['src'],
    manifest: {},
  });
  return findingsOf(findings).map((finding) => finding.message ?? '');
}

describe('SpotBugs source context', () => {
  it('keeps ordinary constructors alongside Spring beans in the same file', () => {
    const source = [
      'import org.springframework.stereotype.*;',
      '@Component class Settings { class Helper {} }',
      '@Service("shop") public class Shop {}',
      '@org.springframework.boot.context.properties.ConfigurationProperties("db") class Db {}',
      '/* @Component */ class Plain {}',
      '@other.Service class Other {}',
    ].join('\n');
    const classes = ['Settings', 'Shop', 'Db', 'Settings$Helper', 'Plain', 'Other'];
    const sites = classes.map((name): Site => [THROW, `p.${name}`, `new p.${name}()`]);

    expect(reported('src/Settings.java', source, sites)).toStrictEqual([
      'new p.Settings$Helper()',
      'new p.Plain()',
      'new p.Other()',
    ]);
  });

  it('uses the Kotlin property type for getter and setter exposure', () => {
    const source = [
      'abstract class ScanSettings(val flags: Set<String>) {',
      '  var excludes: List<String> = listOf()',
      '  val labels: kotlin.collections.Map<String, String> = mapOf()',
      '  var names: MutableList<String> = mutableListOf()',
      '  val ids: Array<String> = arrayOf()',
      '}',
      'class Other(val excludes: MutableSet<String>)',
    ].join('\n');

    expect(
      reported('src/ScanSettings.kt', source, [
        ['EI_EXPOSE_REP', 'p.ScanSettings.getExcludes()', 'ScanSettings.excludes'],
        ['EI_EXPOSE_REP2', 'p.ScanSettings.setExcludes(List)', 'ScanSettings.excludes'],
        ['EI_EXPOSE_REP', 'p.ScanSettings.getFlags()', 'ScanSettings.flags'],
        ['EI_EXPOSE_REP', 'p.ScanSettings.getLabels()', 'ScanSettings.labels'],
        ['EI_EXPOSE_REP2', 'p.ScanSettings.setNames(List)', 'ScanSettings.names'],
        ['EI_EXPOSE_REP', 'p.ScanSettings.getIds()', 'ScanSettings.ids'],
        ['EI_EXPOSE_REP', 'p.Other.getExcludes()', 'Other.excludes'],
        ['EI_EXPOSE_REP', 'p.ScanSettings.snapshot()', 'ScanSettings.excludes'],
      ]),
    ).toStrictEqual([
      'ScanSettings.names',
      'ScanSettings.ids',
      'Other.excludes',
      'ScanSettings.excludes',
    ]);
  });

  it.each(['java.util.List', 'kotlin.collections.MutableList as List'])(
    'keeps the mutable import %s',
    (type) => {
      const source = `import ${type}\nclass Data(val names: List<String>)`;
      expect(
        reported('src/Data.kt', source, [['EI_EXPOSE_REP', 'p.Data.getNames()', 'Data.names']]),
      ).toStrictEqual(['Data.names']);
    },
  );
});
