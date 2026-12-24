import ts from 'typescript';
import { describe, expect, it } from 'vitest';
import {
  bindingMembers as untypedBindingMembers,
  candidatesOf as untypedCandidatesOf,
  declaresCheckable as untypedDeclaresCheckable,
} from './candidates.mts';

const declaresCheckable: (sourceFile: ts.SourceFile, react: boolean) => boolean =
  untypedDeclaresCheckable;

const candidatesOf: (sourceFile: ts.SourceFile) => { readonly name: string }[] =
  untypedCandidatesOf;

const bindingMembers: (parameter: ts.ParameterDeclaration) => Map<string, ts.BindingElement> =
  untypedBindingMembers;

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

function checkable(fileName: string, text: string, react = true): boolean {
  return declaresCheckable(ts.createSourceFile(fileName, text, ts.ScriptTarget.Latest), react);
}

describe('the syntax pre-pass', () => {
  it('finds a component with props only in a .tsx file of a React project', () => {
    const card =
      'export const Card = memo(function Card(props: { a?: number }) { return null; });\n';

    expect([
      checkable('card.tsx', card),
      checkable('card.tsx', card, false),
      checkable('card.ts', card),
      checkable('card.tsx', 'export function Card() { return null; }\n'),
    ]).toEqual([true, false, false, false]);
  });

  it('finds a function with an options parameter', () => {
    expect([
      checkable(
        'run.ts',
        'export function run(task: string, options: { a?: number }) { return task; }\n',
      ),
      checkable(
        'run.ts',
        'export default function ({ left }: { left?: number }) { return left; }\n',
      ),
      checkable('run.ts', 'export const run = (config: RunConfig) => config;\n'),
      checkable('run.ts', 'export const sum = (a: number, b: number) => a + b;\n'),
      checkable('run.ts', 'export const run = (input: api.RunOptions) => input;\n'),
      checkable('run.ts', 'export const run = (input: RunOptions) => input;\n'),
      checkable('run.ts', 'export const run = (input: number) => input;\n'),
    ]).toEqual([true, true, true, false, true, true, false]);
  });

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
