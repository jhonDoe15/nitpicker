import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { findingsOf } from '../../typed/java-values.mts';
import { sarifFindings } from './sarif-reports.mts';
import type { SarifResult } from '../../jpa/jpa-types.mts';
import { withSpotbugsSourceContext } from './spotbugs-context.mts';

const projectWith = useTempProjects('nitpicker-spotbugs-context-');
const THROW = 'CT_CONSTRUCTOR_THROW';
const GONE_KOTLIN = 'src/Gone.kt';

type Site = readonly [string, string, string];

function reported(uri: string, source: string, sites: readonly Site[]): string[] {
  const results = sites.map(([ruleId, first, second], index) => ({
    ruleId,
    message: { text: second, arguments: [first, second] },
    locations: [
      {
        physicalLocation: {
          artifactLocation: { uri },
          region: { startLine: Math.min(index + 1, source.split('\n').length) },
        },
      },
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

  it('matches Spring beans by their nested class chain, not the last name', () => {
    const source = [
      'import org.springframework.context.annotation.Configuration;',
      'import org.springframework.stereotype.Repository;',
      'import org.springframework.stereotype.Controller;',
      'class A { @Configuration class Cfg {} }',
      'class B { class Cfg {} }',
      '@Repository class Store {}',
      '@Controller class Web {}',
    ].join('\n');
    const classes = ['A$Cfg', 'B$Cfg', 'Store', 'Web'];
    const sites = classes.map((name): Site => [THROW, `p.${name}`, `new p.${name}()`]);

    expect(reported('src/A.java', source, sites)).toStrictEqual(['new p.B$Cfg()']);
  });

  it('skips configuration classes at the top level', () => {
    const source = [
      'import org.springframework.context.annotation.Configuration;',
      '@Configuration public class Wiring {}',
      'class Plain {}',
    ].join('\n');
    const sites = ['Wiring', 'Plain'].map((name): Site => [THROW, `p.${name}`, `new p.${name}()`]);

    expect(reported('src/Wiring.java', source, sites)).toStrictEqual(['new p.Plain()']);
  });

  it('matches Kotlin read-only properties by nested class chain', () => {
    const source = [
      'class A { class Box(val items: List<String>) }',
      'class B { class Box(val items: ArrayList<String>) }',
      'class Plain { val labels: Set<String> = setOf() }',
    ].join('\n');

    expect(
      reported('src/A.kt', source, [
        ['EI_EXPOSE_REP', 'p.A$Box.getItems()', 'A$Box.items'],
        ['EI_EXPOSE_REP', 'p.B$Box.getItems()', 'B$Box.items'],
        ['EI_EXPOSE_REP', 'p.Plain.getLabels()', 'Plain.labels'],
      ]),
    ).toStrictEqual(['B$Box.items']);
  });

  it('skips a Kotlin val collection without a setter and keeps other types', () => {
    const source = 'class Holder { val items: List<String> = listOf()\n val count: Int = 0 }';

    expect(
      reported('src/Holder.kt', source, [
        ['EI_EXPOSE_REP', 'p.Holder.getItems()', 'Holder.items'],
        ['EI_EXPOSE_REP2', 'p.Holder.setItems(List)', 'Holder.items'],
        ['EI_EXPOSE_REP', 'p.Holder.getCount()', 'Holder.count'],
      ]),
    ).toStrictEqual(['Holder.count']);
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

  it('keeps findings whose source file is missing', () => {
    const projectRoot = projectWith({ 'README.md': '' });
    const result = (uri: string, ruleId: string, subject: string, field: string): SarifResult => ({
      ruleId,
      message: { arguments: [subject, field] },
      locations: [{ physicalLocation: { artifactLocation: { uri } } }],
    });
    const log = {
      runs: [
        {
          results: [
            result('src/Gone.java', THROW, 'p.Gone', 'new p.Gone()'),
            result(GONE_KOTLIN, 'EI_EXPOSE_REP', 'p.Gone.getItems()', 'Gone.items'),
            result(GONE_KOTLIN, 'EI_EXPOSE_REP', 'p.Gone.getItems()', 'Gone.'),
            {
              ...result(GONE_KOTLIN, 'EI_EXPOSE_REP', 'p.Gone.getItems()', ''),
              message: { arguments: ['p.Gone.getItems()'] },
            },
          ],
        },
      ],
    };

    expect(withSpotbugsSourceContext(log, projectRoot)).toStrictEqual(log);
  });

  it('keeps Kotlin properties without a declared type', () => {
    const source = 'class Holder { val items = listOf("a")\n val tags: Set<String> = setOf() }';

    expect(
      reported('src/Holder.kt', source, [
        ['EI_EXPOSE_REP', 'p.Holder.getItems()', 'Holder.items'],
        ['EI_EXPOSE_REP', 'p.Holder.getTags()', 'Holder.tags'],
      ]),
    ).toStrictEqual(['Holder.items']);
  });

  it('names a managed class after its own name when no nesting chain was recorded', () => {
    const source = 'import org.springframework.stereotype.Component;\n@Component Odd.class Hidden';

    expect(reported('src/Odd.java', source, [[THROW, 'p.Hidden', 'new p.Hidden()']])).toStrictEqual(
      [],
    );
  });
});
