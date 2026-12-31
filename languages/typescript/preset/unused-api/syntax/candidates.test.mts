import ts from 'typescript';
import { describe, expect, it } from 'vitest';
import { bindingMembers, candidatesOf } from './candidates.mts';

function namesIn(text: string): string[] {
  const sourceFile = ts.createSourceFile('a.ts', text, ts.ScriptTarget.Latest);
  return candidatesOf(sourceFile).map(({ name }) => name);
}

function memberNames(parameter: string): string[] {
  const sourceFile = ts.createSourceFile(
    'a.ts',
    `function run(${parameter}) {}`,
    ts.ScriptTarget.Latest,
  );
  const [statement] = sourceFile.statements;
  const [first] =
    statement !== undefined && ts.isFunctionDeclaration(statement) ? statement.parameters : [];
  return first === undefined ? [] : [...bindingMembers(first).keys()];
}

describe('the syntax pre-pass', () => {
  it('lists the function a default export names, and not an export equals', () => {
    expect([
      namesIn('export default (config: Config) => config;'),
      namesIn('export default memo(function (props: Props) { return props; });'),
      namesIn('export = function (config: Config) { return config; };'),
      namesIn('export default 5;'),
    ]).toEqual([['default'], ['default'], [], []]);
  });

  it('names the properties an object pattern destructures, until a rest element', () => {
    expect([
      memberNames('{ a, b: renamed, [computed]: c }'),
      memberNames('{ a, ...rest }'),
      memberNames('options'),
    ]).toEqual([['a', 'b'], [], []]);
  });
});
