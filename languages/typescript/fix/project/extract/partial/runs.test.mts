import type TypeScript from 'typescript';
import { describe, expect, it } from 'vitest';
import { typescriptApi } from '../../../../adapters/typed/typescript-program.mts';
import type { PartialCandidate } from '../typed/extract-types.mts';
import { partialStrategy } from './partial-run-extract.mts';
import { lastStatement, runStatements } from './runs.mts';

const ts = typescriptApi();

function parsed(source: string) {
  const file = ts.createSourceFile('a.ts', source, ts.ScriptTarget.Latest, true);
  const [unit] = file.statements.filter((node) => ts.isFunctionDeclaration(node));
  if (unit === undefined) {
    throw new TypeError('No function');
  }
  return { file, unit };
}

function expressionArrow() {
  const file = ts.createSourceFile('a.ts', 'export default () => 1;', ts.ScriptTarget.Latest, true);
  const [unit] = file.statements.flatMap((node) =>
    ts.isExportAssignment(node) && ts.isArrowFunction(node.expression) ? [node.expression] : [],
  );
  if (unit === undefined) {
    throw new TypeError('No arrow function');
  }
  return { file, unit };
}

function onlyStatementOf(source: string): TypeScript.Statement {
  const [only] = parsed(source).unit.body?.statements ?? [];
  if (only === undefined) {
    throw new TypeError('No statement');
  }
  return only;
}

describe('runStatements', () => {
  it('finds nothing in an expression body', () => {
    const { file, unit } = expressionArrow();
    expect(runStatements(unit, { start: 1, end: 1 }, file)).toBeUndefined();
  });

  it('finds the statements that span the lines', () => {
    const { file, unit } = parsed('function a() {\n  one();\n  two();\n  three();\n}');
    const found = runStatements(unit, { start: 2, end: 3 }, file);
    expect(found?.map((statement) => statement.getText(file))).toEqual(['one();', 'two();']);
  });
});

describe('lastStatement', () => {
  it('is the only statement of a run of one', () => {
    const only = onlyStatementOf('function a() {\n  one();\n}');
    expect(lastStatement([only])).toBe(only);
  });
});

describe('partialStrategy.inputOf', () => {
  it('counts no parameters for a finding without any', () => {
    const { unit } = parsed('function a() {}');
    const match = { file: 'src/a.ts', name: 'a', start: 1, end: 1, side: 'left' };
    const candidate: PartialCandidate = {
      pair: [match, match],
      finding: { verdict: 'partial-run' },
      reported: { tool: 'structure', rule: 'near-duplicate', path: 'src/a.ts', line: 1 },
      first: match,
      second: match,
      runs: [
        { start: 1, end: 2 },
        { start: 3, end: 4 },
      ],
    };
    const facts = { ...match, tokens: 1, final: true, tree: { kind: 'Root', children: [] } };
    const input = partialStrategy.inputOf(candidate, {
      matches: [],
      notes: [],
      units: [facts],
      nodes: [unit],
    });
    expect([input.engineHoles, input.label, input.runs, input.units]).toEqual([
      0,
      'a',
      [
        { start: 1, end: 2 },
        { start: 3, end: 4 },
      ],
      [unit, unit],
    ]);
  });
});
