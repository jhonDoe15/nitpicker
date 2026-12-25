import { describe, expect, it } from 'vitest';
import {
  absolute,
  analyze,
  categories,
  other,
  plain,
  productionAt,
  scanned,
} from '../test-support/runtime-data.mts';

const RULES = [productionAt('rules/smells/leaving.py'), productionAt('rules/source_lines.py')];
const HELPER = other('tests/rules_path.py');
const ADDED = { 'tests/rules_path.py': scanned({ paths: ['rules'] }) };

function categoryOf(
  statement: ReturnType<typeof absolute>,
  literals: Readonly<Record<string, unknown>> = ADDED,
) {
  const report = analyze({
    modules: RULES,
    others: [other('tests/test_a.py'), HELPER],
    imports: { 'tests/test_a.py': [absolute('tests', 'rules_path'), statement] },
    literals,
  });
  return categories(report)['tests/test_a.py'];
}

describe('imports through a folder that a test puts on the import path', () => {
  it.each([
    ['a module of a package there', absolute('smells.leaving', 'leaves_loops')],
    ['a submodule by its name', absolute('smells', 'leaving')],
    ['a module by its bare name', plain('source_lines')],
  ])('reach %s', (_, statement) => {
    expect(categoryOf(statement)).toBe('direct-production-runtime');
  });

  it.each([
    ['a name that the folder does not hold', absolute('smelling.leaving', 'leaves_loops'), ADDED],
    ['the same import without the added folder', absolute('smells.leaving', 'leaves_loops'), {}],
    [
      'the same import with another folder added',
      absolute('smells.leaving', 'leaves_loops'),
      { 'tests/rules_path.py': scanned({ paths: ['tools'] }) },
    ],
  ])('do not reach %s', (_, statement, literals) => {
    expect(categoryOf(statement, literals)).toBe('no-production-runtime');
  });

  it('reach a module that is loaded by its name', () => {
    const report = analyze({
      modules: RULES,
      others: [other('tests/test_a.py'), HELPER],
      imports: { 'tests/test_a.py': [] },
      literals: { ...ADDED, 'tests/test_a.py': scanned({ strings: ['smells.leaving', 'json'] }) },
    });

    expect(report.findings).toEqual([]);
  });

  it('prefer the module that the project root holds', () => {
    const report = analyze({
      modules: [productionAt('app/run.py'), productionAt('rules/app/run.py')],
      others: [other('tests/test_a.py'), HELPER],
      imports: { 'tests/test_a.py': [absolute('app.run', 'run')] },
      literals: ADDED,
    });

    expect(report.tests.map(({ directProductionModules }) => directProductionModules)).toEqual([
      ['app/run.py'],
    ]);
  });
});
