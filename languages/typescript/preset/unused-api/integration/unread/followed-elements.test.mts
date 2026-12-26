import { describe, expect, it } from 'vitest';
import { analyzeFiles, summarize } from '../../test-support/project.mts';

const PART = `type Props = { label: string; tone: string };
export const Part = ({ label }: Props) => <b>{label}</b>;
`;
const PART_MADE = '<Part label="a" tone={String(1)} />';
const MARKED = '<Part label="a" tone="b" />';

function unread(code: string, more: Readonly<Record<string, string>> = {}): string[] {
  const app = `import { type ReactElement, type ReactNode, Component, useCallback, useEffect } from 'react';
import { List, useTabs } from 'lists';
import { Part } from './part';
type Kids = { children: ReactElement<Record<string, unknown>> };
const Box = ({ children }: Kids) => <i {...children.props} />;
const Plain = ({ children }: { children: ReactNode }) => <p>{children}</p>;
const Wrap = ({ all }: { all: ReactNode }) => <List all={all} />;
${code}
export const root = <><Box>{JSON.parse('null')}</Box><App /></>;
`;
  const found = summarize(analyzeFiles({ 'src/part.tsx': PART, 'src/app.tsx': app, ...more }));
  return found.filter((line) => line.endsWith('Part.tone'));
}

describe('an element that is followed to where it is shown', () => {
  it.each([
    [
      'a variable',
      `const App = () => { const part = ${PART_MADE}; return <Plain>{part}</Plain>; };`,
    ],
    [
      'a variable that is set later and tested',
      `const App = () => { let part = null; if (Math.random() > 1) { part = ${PART_MADE};
} return part ? <Plain>{part}</Plain> : <b />; };`,
    ],
    [
      'a list that is filled',
      `const App = () => { const all: ReactNode[] = []; all.push(${PART_MADE});
return all.length > 0 && <Plain>{all}</Plain>; };`,
    ],
    [
      'a function',
      `const App = () => { function part() { return ${PART_MADE}; } return <Plain>{part()}</Plain>; };`,
    ],
    [
      'a function that a hook keeps and a list of a library calls',
      `const App = () => { const item = useCallback(() => ${PART_MADE}, []); return <List item={item} />; };`,
    ],
    [
      'the element around it in a variable',
      `const App = () => { const all = <Plain>${PART_MADE}</Plain>; return <Box>{all}</Box>; };`,
    ],
    [
      'a variable that a hook depends on',
      `const App = () => { const part = ${PART_MADE}; useEffect(() => {}, [part]); return <Plain>{part}</Plain>; };`,
    ],
    [
      'a variable with the name of an HTML tag',
      `const App = () => { const header = ${PART_MADE}; return <header>{header}</header>; };`,
    ],
    [
      'a list of a project component',
      `const App = () => { const all = [1].map(() => ${PART_MADE}); return <Wrap all={all} />; };`,
    ],
    ['a function below its parent', `const App = () => <List>{() => ${PART_MADE}}</List>;`],
    [
      'a method',
      `class App extends Component { part() { return ${PART_MADE};
} render() { return <Plain>{this.part()}</Plain>; } }`,
    ],
    [
      'a variable of another function with the name of one that is not followed',
      `const Other = () => { const part = ${PART_MADE}; return <Plain>{part}</Plain>; };
const App = () => { const part = <b />; return <><Other /><Box>{part}</Box></>; };`,
    ],
  ])('is reported when only %s holds it', (_name, code) => {
    expect(unread(code)).toEqual(['unused-prop src/part.tsx Part.tone']);
  });

  it.each([
    [
      'variables hand it to a reader',
      `const App = () => { const part = ${PART_MADE}; const same = part; return <Box>{same}</Box>; };`,
    ],
    [
      'a method hands it to a reader',
      `class App extends Component { part = () => ${PART_MADE}; render() { return <Box>{this.part()}</Box>; } }`,
    ],
    [
      'a variable gets it only when it is empty',
      `const App = () => { let part = null; part ??= ${PART_MADE}; return <Box>{part}</Box>; };`,
    ],
    [
      'an assignment is itself a value',
      `const App = () => { let own; const part = (own = ${PART_MADE}); return <Box>{part}</Box>; };`,
    ],
    [
      'it follows a comma',
      `const App = () => { const part = (Math.random(), ${PART_MADE}); return <Box>{part}</Box>; };`,
    ],
    [
      'it goes to the front of a list',
      `const App = () => { const all: any[] = []; all.unshift(${PART_MADE}); return <Box>{all[0]}</Box>; };`,
    ],
    [
      'a call gets the function that makes it',
      `const show = (make: () => any) => <Box>{make()}</Box>;
const App = () => <Plain>{show(() => ${PART_MADE})}</Plain>;`,
    ],
    [
      'a getter gives it back',
      `class App extends Component { get part() { return ${PART_MADE}; } render() { return <Box>{this.part}</Box>; } }`,
    ],
    [
      'a component behind a cast is called like a function',
      `const Shown = (() => ${PART_MADE}) as () => any; const App = () => <Box>{Shown()}</Box>;`,
    ],
    [
      'a list with a second name is filled',
      `const App = () => { const all: any[] = []; const same = all; same.push(${PART_MADE});
return <Box>{all[0]}</Box>; };`,
    ],
    [
      'a list with a second name from an assignment is filled',
      `const App = () => { const all: any[] = []; let same: any[] = []; same = all; same.push(${PART_MADE});
return <Box>{all[0]}</Box>; };`,
    ],
    [
      'the list of an object is filled',
      `const App = () => { const by: any = { a: [] }; const all = by.a; all.push(${PART_MADE});
return <Box>{by.a}</Box>; };`,
    ],
    [
      'it is in a list that a hook gets after a name',
      `const App = () => { const tab = useTabs('id', [${PART_MADE}]); return <Box>{tab}</Box>; };`,
    ],
    [
      'only other code calls the method',
      `export class App extends Component { part() { return ${PART_MADE}; } render() { return <b />; } }`,
    ],
    [
      'another file may use the variable',
      `export const part = ${PART_MADE}; const App = () => <b />;`,
    ],
    [
      'an export list names the function',
      `const part = () => ${PART_MADE}; const App = () => <b />; export { part };`,
    ],
    [
      'an object holds the function',
      `export const cells = { part: () => ${PART_MADE} }; const App = () => <Plain>{cells.part()}</Plain>;`,
    ],
    [
      'a component is called like a function',
      `function Shown() { return ${PART_MADE}; } const App = () => <Box>{Shown()}</Box>;`,
    ],
    [
      'a function gives its marker to a library',
      `const App = () => { const part = () => ${MARKED}; return <List filter={part()} />; };`,
    ],
    [
      'a project component may hand the marker in a list on to a library',
      `const App = () => { const all = [${MARKED}]; return <Wrap all={all} />; };`,
    ],
    [
      'a project component may hand the marker of a method on to a library',
      `class App extends Component { part() { return ${MARKED}; } render() { return <Wrap all={this.part()} />; } }`,
    ],
    [
      'a project component gets the marker in a list of its attribute',
      `const App = () => <Wrap all={[${MARKED}]} />;`,
    ],
  ])('is left alone when %s', (_name, code) => {
    expect(unread(code)).toEqual([]);
  });

  it.each([
    [20, 1],
    [21, 0],
  ])('through %i steps is reported %i times', (steps, times) => {
    const names = Array.from(
      { length: steps - 1 },
      (_, at) => `const p${String(at + 1)} = p${String(at)};`,
    );
    const last = `p${String(steps - 1)}`;
    const code = `const App = () => { const p0 = ${PART_MADE}; ${names.join(' ')} return <Plain>{${last}}</Plain>; };`;

    expect(unread(code)).toHaveLength(times);
  });
});

it('is left alone when an import type takes the type of the component', () => {
  const taken = {
    'src/tone.ts': "export type Tone = Parameters<typeof import('./part').Part>[0]['tone'];\n",
  };

  expect(unread(`const App = () => ${PART_MADE};`, taken)).toEqual([]);
  expect(unread(`const App = () => ${PART_MADE};`)).toHaveLength(1);
});
