import { describe, expect, it } from 'vitest';
import { make } from '../../near-duplicates/tree/nodes.mts';
import { troubleshootingSentence } from '../../messages/troubleshooting.mts';
import type { TreeNode } from '../../near-duplicates/tree/tree-types.mts';
import type { Finding } from '../../values/findings.mts';
import { withEngineNoticesSync } from '../../engine/notices/notice-scope.mts';
import { sharedFactFindings } from '../facts/evaluate.mts';

const FILE = 'src/Checks.java';
const HELP = String(troubleshootingSentence('a-rule-crashes'));

function positive(value: string): TreeNode {
  const operand = make('name', [], { binding: 'bound', value, text: value });
  const zero = make('literal', [], { literal: 'number', value: '0' });
  return make('binary', [operand, zero], { value: '>', text: `${value} > 0` });
}

function absorbing(): TreeNode {
  const negated = make('unary', [positive('a')], { value: '!' });
  const both = make('binary', [negated, positive('b')], { value: '&&' });
  return make('binary', [positive('a'), both], { value: '||', text: 'a > 0 || !(a > 0) && b > 0' });
}

function functionUnit(name: string, condition: TreeNode, line: number) {
  const body = make('block', [make('if', [condition, make('block')], { start: line })]);
  const tree = make('function', [make('type'), make('block'), body]);
  return { file: FILE, name, start: line, end: line + 2, tokens: 100, final: true, tree };
}

const SHAPELESS = make('binary', [], { value: '||' });

function found(rule: string, units: readonly unknown[]): Finding[] {
  const facts = { modules: [{ file: FILE, role: 'production' }], nearDuplicateUnits: units };
  return sharedFactFindings(facts, {
    language: 'java',
    analyzerName: 'structure',
    rules: [rule],
  });
}

function message(where: string): string {
  return (
    `\`shorter-condition\` crashed on ${where} (Reduce of empty array with no initial value), ` +
    'so it did not check that code. The other checks still ran. This is a bug in nitpicker, ' +
    'not in your code: please report it. Until it is fixed, an exception for ' +
    `\`shorter-condition\` on the file stops this error. ${HELP}`
  );
}

describe('a rule that crashes on one function', () => {
  const sound = functionUnit('Checks.sound(2)', absorbing(), 2);

  it('keeps the findings of the other functions and names the one it did not check', () => {
    const units = [functionUnit('Checks.odd(0)', SHAPELESS, 10), sound];
    const findings = found('shorter-condition', units);

    expect(findings.map(({ rule, symbol }) => [rule, symbol])).toEqual([
      ['rule-crashed', undefined],
      ['shorter-condition', 'Checks.sound(2)'],
    ]);
    expect(findings[0]).toEqual({
      tool: 'structure',
      rule: 'rule-crashed',
      path: FILE,
      identity: 'rule-crashed:shorter-condition',
      message: message('`Checks.odd(0)`'),
      classification: 'tool-error',
    });
  });

  it('reports one error for a file, however many of its functions crash', () => {
    const units = [1, 2, 3, 4, 5].map((index) =>
      functionUnit(`Checks.odd${String(index)}(0)`, SHAPELESS, index * 10),
    );

    expect(found('shorter-condition', units).map((finding) => finding.message)).toEqual([
      message('`Checks.odd1(0)`, `Checks.odd2(0)`, `Checks.odd3(0)` and 2 more'),
    ]);
  });

  it('reports a near-duplicate run the engine cannot finish, and runs the other rules', () => {
    const units = [functionUnit('Checks.odd(0)', SHAPELESS, 10), sound];
    const facts = { modules: [{ file: FILE, role: 'production' }], nearDuplicateUnits: units };
    const { value, failures } = withEngineNoticesSync(() =>
      sharedFactFindings(facts, {
        language: 'java',
        analyzerName: 'structure',
        rules: ['near-duplicate', 'shorter-condition'],
      }),
    );

    expect(value.map(({ rule, path }) => [rule, path])).toEqual([
      ['rule-crashed', FILE],
      ['shorter-condition', FILE],
    ]);
    expect(failures.map(({ identity }) => identity)).toEqual([
      'engine-unavailable:near-duplicate-report',
    ]);
  });
});
