import { describe, expect, it } from 'vitest';
import { analyzeFiles, summarize } from '../../test-support/project.mts';

const PART = `type Props = { label: string; tone: string };
export const Part = ({ label }: Props) => <b>{label}</b>;
`;
const PART_MADE = '<Part label="a" tone={String(1)} />';
const MARKED = '<Part label="a" tone="b" />';

function unread(code: string, more: Readonly<Record<string, string>> = {}): string[] {
  const app = `import { type ReactElement, type ReactNode, Component, useCallback } from 'react';
import { List } from 'lists';
import { Part } from './part';
type Kids = { children: ReactElement<Record<string, unknown>> };
const Box = ({ children }: Kids) => <i {...children.props} />;
const Plain = ({ children }: { children: ReactNode }) => <p>{children}</p>;
${code}
export const root = <><Box><b /></Box><App /></>;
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
      `const cells = { part: () => ${PART_MADE} }; const App = () => <Plain>{cells.part()}</Plain>;`,
    ],
    [
      'a component is called like a function',
      `function Shown() { return ${PART_MADE}; } const App = () => <Box>{Shown()}</Box>;`,
    ],
    [
      'a function gives its marker to a library',
      `const App = () => { const part = () => ${MARKED}; return <List filter={part()} />; };`,
    ],
  ])('is left alone when %s', (_name, code) => {
    expect(unread(code)).toEqual([]);
  });

  it('is left alone after more variables than are followed', () => {
    const names = Array.from(
      { length: 30 },
      (_, at) => `const p${String(at + 1)} = p${String(at)};`,
    );
    const code = `const App = () => { const p0 = ${PART_MADE}; ${names.join(' ')} return <Plain>{p30}</Plain>; };`;

    expect(unread(code)).toEqual([]);
  });
});

it('is left alone when an import type takes the type of the component', () => {
  const taken = {
    'src/tone.ts': "export type Tone = Parameters<typeof import('./part').Part>[0]['tone'];\n",
  };

  expect(unread(`const App = () => ${PART_MADE};`, taken)).toEqual([]);
  expect(unread(`const App = () => ${PART_MADE};`)).toHaveLength(1);
});
