import type { Rule } from 'eslint';
import { afterAll, describe, expect, it } from 'vitest';
import { outsideRecords } from './list-records.mts';
import { reactProject, reactProjectLint, removeReactProject } from './react-project-lint.mts';

const root = reactProject({ react: '19.0.0', 'react-dom': '19.0.0' });
const lint = await reactProjectLint(root);

afterAll(() => {
  removeReactProject(root);
});

const header = [
  "import type { ReactNode } from 'react';",
  'declare function KeyValues(props: { entries: [ReactNode, ReactNode][] }): ReactNode;',
  'declare function Details(props: { text: string }): ReactNode;',
  'declare function formatTime(time: string): string;',
].join('\n');

function missingKeys(findings: readonly string[]): string[] {
  return findings.filter((id) => id === 'react-x/no-missing-key');
}

describe('react-x/no-missing-key and arrays used as records', () => {
  it.each([
    [
      'a [label, element] pair passed as data',
      "export const Panel = ({ revision }: { revision: string }) => <KeyValues entries={[['Revision', <span>{revision}</span>]]} />;",
    ],
    [
      'a pair pushed onto a list typed as tuples',
      'export function Panel({ metrics }: { metrics: { name: string; value: string }[] }) { const entries: [ReactNode, ReactNode][] = []; for (const metric of metrics) { entries.push([<span>{metric.name}</span>, metric.value]); } return <KeyValues entries={entries} />; }',
    ],
    [
      'a pair returned per item by map',
      'export function Panel({ errors }: { errors: Record<string, string> }) { return <KeyValues entries={Object.entries(errors).map(([time, text]) => [formatTime(time), <Details text={text} />])} />; }',
    ],
    [
      'an element in a variable typed as a tuple alias',
      'type Row = readonly [ReactNode, ReactNode]; export function Panel() { const row: Row = [<b>a</b>, <i>b</i>]; return <KeyValues entries={[[row[0], row[1]]]} />; }',
    ],
    [
      'a list of tuples written with Array<...>',
      'export function Panel() { const rows: Array<[ReactNode, ReactNode]> = [[<b>a</b>, <i>b</i>]]; return <KeyValues entries={rows} />; }',
    ],
    [
      'a tuple written with as',
      'export function Panel() { return <KeyValues entries={[[<b>a</b>, <i>b</i>] as [ReactNode, ReactNode]]} />; }',
    ],
    [
      'a label with a conditional element',
      "export const Panel = ({ on }: { on: boolean }) => <KeyValues entries={[['Revision', on ? <b>a</b> : null]]} />;",
    ],
    [
      'a label with a guarded element',
      "export const Panel = ({ on }: { on: boolean }) => <KeyValues entries={[['Revision', on && <b>a</b>]]} />;",
    ],
    [
      'a label with a fragment',
      "export const Panel = () => <KeyValues entries={[['Revision', <>a</>]]} />;",
    ],
    [
      'a pair returned from a block body',
      'export function Panel({ xs }: { xs: string[] }) { return <KeyValues entries={xs.map((x) => { return [x, <b>{x}</b>]; })} />; }',
    ],
    [
      'a pair pushed onto an untyped list',
      "export function Panel() { const entries = []; entries.push(['Revision', <b>a</b>]); return <KeyValues entries={entries} />; }",
    ],
  ])('lets %s through', async (_name, body) => {
    expect(missingKeys(await lint(`${header}\n${body}`))).toEqual([]);
  });

  it.each([
    [
      'a map that renders elements as children',
      'export const List = ({ items }: { items: { name: string }[] }) => <ul>{items.map((item) => <li>{item.name}</li>)}</ul>;',
      1,
    ],
    [
      'an array of elements rendered as children',
      'export function Row() { const cells = [<td>a</td>, <td>b</td>]; return <tr>{cells}</tr>; }',
      2,
    ],
    [
      'elements pushed onto an untyped list',
      'export function Row() { const cells = []; cells.push([<td>a</td>, <td>b</td>]); return <tr>{cells}</tr>; }',
      2,
    ],
    [
      'a conditional element first in an array',
      'export function Row({ on }: { on: boolean }) { return <tr>{[on ? <td>a</td> : null, <td>b</td>]}</tr>; }',
      2,
    ],
    [
      'children that start with a text label',
      "export const List = () => <ul>{['Title', <li>a</li>, <li>b</li>]}</ul>;",
      2,
    ],
    [
      'children that start with an empty slot',
      'export const List = () => <ul>{[null, <li>a</li>, <li>b</li>]}</ul>;',
      2,
    ],
    [
      'a label and an element stored and rendered as children',
      'export function List({ title }: { title: string }) { const items = [title, <li>a</li>]; return <ul>{items}</ul>; }',
      1,
    ],
    [
      'pairs returned by a map rendered as children',
      'export const List = ({ xs }: { xs: string[] }) => <ul>{xs.map((x) => [x, <li>{x}</li>])}</ul>;',
      1,
    ],
    [
      'a pair rendered directly inside a children array',
      "export const List = () => <ul>{[['a', <li>a</li>]]}</ul>;",
      1,
    ],
    [
      'elements in a variable typed with an alias that refers back to itself',
      'type A = B; type B = A; export function Row() { const row: A = [<td>a</td>, <td>b</td>]; return <tr>{row}</tr>; }',
      2,
    ],
    [
      'elements passed to a plain function',
      'declare function add(cells: unknown): void; export function Row() { add([<td>a</td>, <td>b</td>]); return <tr />; }',
      2,
    ],
    [
      'elements pushed onto an undeclared list',
      'export function Row() { missing.push([<td>a</td>, <td>b</td>]); return <tr />; }',
      2,
    ],
  ])('still reports %s', async (_name, body, count) => {
    expect(missingKeys(await lint(`${header}\n${body}`))).toHaveLength(count);
  });
});

describe('the react project lint helper', () => {
  it('reports the message of a failure that has no rule', async () => {
    expect(await lint('export const = ;')).toEqual([
      'Parsing error: Variable declaration expected.',
    ]);
  });
});

function isContext(value: object): value is Rule.RuleContext {
  return 'report' in value;
}

function isDescriptor(value: object): value is Rule.ReportDescriptor {
  return 'message' in value;
}

function contextOf(report: (descriptor: Report) => void, ast: unknown): Rule.RuleContext {
  const context = { sourceCode: { ast }, report };
  if (!isContext(context)) {
    throw new Error('The context lost its shape.');
  }
  return context;
}

function descriptorOf(node: unknown): Rule.ReportDescriptor {
  const descriptor = { node, message: 'found' };
  if (!isDescriptor(descriptor)) {
    throw new Error('The descriptor lost its shape.');
  }
  return descriptor;
}

type Report = { readonly node?: unknown };

describe('outsideRecords', () => {
  function filtered(ast: unknown, node: unknown): readonly Report[] {
    const reports: Report[] = [];
    const rule: Rule.RuleModule = {
      create: (context) => {
        context.report(descriptorOf(node));
        return {};
      },
    };
    outsideRecords(rule).create(
      contextOf((descriptor) => {
        reports.push(descriptor);
      }, ast),
    );
    return reports;
  }

  const element = { type: 'JSXElement' };
  const holder = { type: 'ArrayExpression', elements: [element, element], parent: { type: 'X' } };

  it('keeps a report that names no node', () => {
    expect(filtered({}, 'text')).toHaveLength(1);
  });

  it('fails when the source has no program node', () => {
    const child = { ...element, parent: holder };
    expect(() => filtered({}, child)).toThrow('The source has no program node.');
  });
});
