import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import type { SarifLog, SarifResult } from '../../jpa/jpa-types.mts';
import { withSpotbugsEngineResults } from './engine/spotbugs-engine-findings.mts';
import { withoutClassesWithoutSource } from './spotbugs-sources.mts';

const projectWith = useTempProjects('nitpicker-spotbugs-sources-');

function result(rule: string, uri: string): SarifResult {
  return {
    ruleId: rule,
    message: { text: rule, arguments: [] },
    locations: [{ physicalLocation: { artifactLocation: { uri }, region: { startLine: 3 } } }],
  };
}

function log(...results: readonly SarifResult[]): SarifLog {
  return { version: '2.1.0', runs: [{ tool: { driver: { name: 'SpotBugs' } }, results }] };
}

function rulesOf(kept: SarifLog): unknown[] {
  return (kept.runs ?? []).flatMap((run) => (run.results ?? []).map((entry) => entry.ruleId));
}

describe('withoutClassesWithoutSource', () => {
  it('counts an engine result placed in a file that does not exist instead of dropping it quietly', () => {
    const root = projectWith({ 'shop/Cart.java': 'class Cart {}\n' });
    const merged = withSpotbugsEngineResults(
      log(),
      log(
        result('RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE', 'shop@order/Cart.java'),
        result('DC_DOUBLECHECK', 'shop/Cart.java'),
      ),
    );

    const { log: kept, unplaced } = withoutClassesWithoutSource(merged, root);

    expect(rulesOf(kept)).toStrictEqual(['DC_DOUBLECHECK']);
    expect(unplaced).toStrictEqual([
      {
        tool: 'spotbugs',
        rule: 'processing-error',
        path: '.',
        identity: 'processing-error:spotbugs-engine-places',
        message:
          'nitpicker placed 1 engine SpotBugs findings in files that do not exist, so they are not shown: ' +
          'RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE in shop@order/Cart.java',
        classification: 'descriptive',
      },
    ]);
  });

  it('names the first few unplaced engine results and counts the rest', () => {
    const root = projectWith({ 'shop/Cart.java': 'class Cart {}\n' });
    const lost = ['A', 'B', 'C', 'D', 'E', 'F', 'G'].map((name) =>
      result('DC_DOUBLECHECK', `x/${name}.java`),
    );

    const { unplaced } = withoutClassesWithoutSource(
      withSpotbugsEngineResults(log(), log(...lost)),
      root,
    );

    expect(unplaced[0]?.message).toMatch(
      /^nitpicker placed 7 engine .* in x\/E\.java and 2 more$/u,
    );
  });

  it('drops a SpotBugs result on a class without source quietly, as for generated code', () => {
    const root = projectWith({ 'shop/Cart.java': 'class Cart {}\n' });
    const jvm = log(
      result('URF_UNREAD_FIELD', 'gen/Built.java'),
      result('URF_UNREAD_FIELD', 'shop/Cart.java'),
    );

    const { log: kept, unplaced } = withoutClassesWithoutSource(
      withSpotbugsEngineResults(jvm, log()),
      root,
    );

    expect([rulesOf(kept), unplaced]).toStrictEqual([['URF_UNREAD_FIELD'], []]);
  });

  it('drops unlined Groovy bytecode and generated members but keeps handwritten methods', () => {
    const uri = 'Coord.groovy';
    const root = projectWith({
      [uri]: 'class Coord {\n  String key\n  boolean matches() { true }\n}',
    });
    const cast = 'BC_VACUOUS_INSTANCEOF';
    const lazy = 'LI_LAZY_INIT_STATIC';
    const unlined = { physicalLocation: { artifactLocation: { uri } } };
    const physicalLocation = { ...unlined.physicalLocation, region: { startLine: 3 } };
    const named = (fullyQualifiedName: string) => ({
      ruleId: lazy,
      locations: [{ physicalLocation, logicalLocations: [{ fullyQualifiedName }] }],
    });
    const handwritten = named('Coord$Nested.matches()');
    const report = log(
      { ruleId: cast, locations: [unlined] },
      { ruleId: lazy, locations: [unlined] },
      named('Coord.$staticClassInfo'),
      handwritten,
      result(cast, uri),
    );

    const { log: kept, unplaced } = withoutClassesWithoutSource(report, root);

    expect(kept).toStrictEqual(log(handwritten, result(cast, uri)));
    expect(unplaced).toStrictEqual([]);
  });

  it('drops inline bytecode beyond Kotlin sources, including the line after a final newline', () => {
    const script = 'setup.gradle.kts';
    const source = 'Names.kt';
    const root = projectWith({ [script]: 'one\r\ntwo\r\n', [source]: 'one\ntwo' });
    const cast = 'BC_BAD_CAST_TO_ABSTRACT_COLLECTION';
    const at = (uri: string, startLine: number) => ({
      ruleId: cast,
      locations: [{ physicalLocation: { artifactLocation: { uri }, region: { startLine } } }],
    });
    const real = [at(script, 2), at(source, 2)];
    const report = log(...real, at(script, 3), at(source, 95));

    const { log: kept, unplaced } = withoutClassesWithoutSource(report, root);

    expect(kept).toStrictEqual(log(...real));
    expect(unplaced).toStrictEqual([]);
  });

  it('keeps a Kotlin finding whose source path is a directory', () => {
    const root = projectWith({ 'Dir.kt/inner.txt': 'x' });
    const finding = {
      ruleId: 'BC_BAD_CAST_TO_ABSTRACT_COLLECTION',
      locations: [
        { physicalLocation: { artifactLocation: { uri: 'Dir.kt' }, region: { startLine: 95 } } },
      ],
    };

    const { log: kept, unplaced } = withoutClassesWithoutSource(log(finding), root);

    expect(kept).toStrictEqual(log(finding));
    expect(unplaced).toStrictEqual([]);
  });

  it('keeps a result without a file', () => {
    const root = projectWith({});
    const located = { ruleId: 'SE_BAD_FIELD', message: { text: 'x' } };

    const { log: kept, unplaced } = withoutClassesWithoutSource(log(located), root);

    expect([rulesOf(kept), unplaced]).toStrictEqual([['SE_BAD_FIELD'], []]);
  });
});
