import { describe, expect, it } from 'vitest';
import { analyzeFiles, summarize } from '../../test-support/project.mts';

const PART = `type Props = { label: string; tone: string };
export const Part = ({ label }: Props) => <b>{label}</b>;
`;
const PART_MADE = '<Part label="a" tone={String(1)} />';
const BOX = `import type { ReactElement, ReactNode } from 'react';
const _Box = ({ children }: { children: ReactNode }) => <i {...(children as ReactElement<object>).props} />;
export const Box = _Box;
`;

function unread(files: Readonly<Record<string, string>>): string[] {
  const found = summarize(analyzeFiles({ 'src/part.tsx': PART, 'src/box.tsx': BOX, ...files }));
  return found.filter((line) => line.endsWith('Part.tone'));
}

function app(code: string, imports = ''): string {
  return `import { Children, type ReactElement, type ReactNode } from 'react';
import { Part } from './part';
import { Box } from './box';
${imports}
${code}
export const root = <><Box><b /></Box><App /></>;
`;
}

const REPORTED = ['unused-prop src/part.tsx Part.tone'];

describe('an element beside a reader of all props', () => {
  it.each([
    [
      'the reader gets other elements',
      `export const cells = { part: () => ${PART_MADE} };
const App = () => <><p>{cells.part()}</p></>;`,
    ],
    [
      'a wrapper of the reader gets other elements',
      `const Hint = ({ children }: { children: ReactNode }) => <Box>{children}</Box>;
export const cells = { part: () => ${PART_MADE} };
const App = () => <><Hint><b /></Hint><p>{cells.part()}</p></>;`,
    ],
    [
      'the reader takes the props of a form',
      `type Form = { id: string; props: object };
const show = (form: Form) => JSON.stringify({ ...form.props });
export const cells = { part: () => ${PART_MADE} };
const App = () => <p title={show({ id: 'a', props: {} })}>{cells.part()}</p>;`,
    ],
    [
      'the reader has a prop of its own with the name props',
      `const Fields = ({ props, name }: { props: object; name: string }) => <i {...props}>{name}</i>;
export const cells = { part: () => ${PART_MADE} };
const App = () => <><Fields props={{}} name="a" /><p>{cells.part()}</p></>;`,
    ],
    [
      'the reader takes the props of a record',
      `const flat = (item: Record<string, unknown>) => ({ ...(item['props'] as object) });
export const cells = { part: () => ${PART_MADE} };
const App = () => <p title={String(flat({ a: 1 }))}>{cells.part()}</p>;`,
    ],
    [
      'the reader takes the props of a value that also has members no element has',
      `const show = (node: any) => node.depth > 1 ? '' : JSON.stringify({ ...node.props });
export const cells = { part: () => ${PART_MADE} };
const App = () => <p title={show(JSON.parse('null'))}>{cells.part()}</p>;`,
    ],
    [
      'the reader takes the props of a data file',
      `declare const require: (name: string) => any;
const page = require('./page.json');
export const cells = { part: () => ${PART_MADE} };
const App = () => <p title={JSON.stringify({ ...page.props })}>{cells.part()}</p>;`,
    ],
  ])('is reported when %s', (_name, code) => {
    expect(unread({ 'src/app.tsx': app(code) })).toEqual(REPORTED);
  });

  it.each([
    [
      'a wrapper hands it to the reader',
      `const Hint = ({ children }: { children: ReactNode }) => <Box>{children}</Box>;
const App = () => <Hint>${PART_MADE}</Hint>;`,
    ],
    [
      'a wrapper hands it on by another prop',
      `const Hint = ({ icon }: { icon: ReactNode }) => <Box>{icon}</Box>;
const App = () => <Hint icon={${PART_MADE}} />;`,
    ],
    [
      'a wrapper hands all its props to the reader',
      `const Hint = (props: { children: ReactNode }) => <Box {...props} />;
const App = () => <Hint>${PART_MADE}</Hint>;`,
    ],
    [
      'a function hands it to the reader',
      `const hint = (part: ReactNode) => <Box>{part}</Box>;
const App = () => <p>{hint(${PART_MADE})}</p>;`,
    ],
    [
      'a list hands it to the reader',
      `const App = () => <>{[1].map(() => ${PART_MADE}).map((part) => <Box>{part}</Box>)}</>;`,
    ],
    [
      'a list that is filled later hands it to the reader',
      `const App = () => { const all: ReactNode[] = []; all.push(${PART_MADE}); return <Box>{all[0]}</Box>; };`,
    ],
    [
      'the reader looks below the element it gets',
      `const Deep = ({ children }: { children: ReactElement<{ children: ReactElement<object> }> }) =>
  <i {...children.props.children.props} />;
const App = () => { const all = <p>${PART_MADE}</p>; return <Deep>{all}</Deep>; };`,
    ],
    [
      'the reader goes through all its children',
      `const All = ({ children }: { children: ReactNode }) => <>{Children.map(children, (child) => {
  const { props } = child as ReactElement<object>; return <i {...props} />; })}</>;
const App = () => <All><b />${PART_MADE}</All>;`,
    ],
    [
      'the reader gets a value that is not followed',
      `export const cells = { part: () => ${PART_MADE} };
const App = () => <Box>{cells.part()}</Box>;`,
    ],
    [
      'the reader gets props that are not known',
      `export const cells = { part: () => ${PART_MADE} };
const Hint = (props: { children: ReactNode }) => <Box {...props} />;
const App = () => <><Hint {...JSON.parse('{}')} /><p>{cells.part()}</p></>;`,
    ],
    [
      'the reader is handed on',
      `export const cells = { part: () => ${PART_MADE} }; const parts = { Box };
const App = () => <><parts.Box><b /></parts.Box><p>{cells.part()}</p></>;`,
    ],
    [
      'the reader takes the props of any value',
      `const show = (value: any) => JSON.stringify({ ...value.props });
export const cells = { part: () => ${PART_MADE} };
const App = () => <p title={show(JSON.parse('null'))}>{cells.part()}</p>;`,
    ],
    [
      'the reader also takes lists and texts',
      `const show = (node: any): string => Array.isArray(node) || node.length === 0
  ? node.map(show).join('') : JSON.stringify({ ...node.props });
export const cells = { part: () => ${PART_MADE} };
const App = () => <p title={show(JSON.parse('null'))}>{cells.part()}</p>;`,
    ],
  ])('is left alone when %s', (_name, code) => {
    expect(unread({ 'src/app.tsx': app(code) })).toEqual([]);
  });

  it.each([
    ['another name', "import { Box as Frame } from './box';", 'Frame'],
    ['a namespace', "import * as boxes from './box';", 'boxes.Box'],
    ['the default name', "import Frame from './frame';", 'Frame'],
    ['a name given by an export list', "import { Edge } from './frame';", 'Edge'],
  ])('is left alone when the reader is imported by %s', (_name, imports, tag) => {
    const frame = "import { Box } from './box';\nexport { Box as Edge };\nexport default Box;\n";
    const code = `const App = () => <><${tag}>${PART_MADE}</${tag}></>;`;

    expect(unread({ 'src/app.tsx': app(code, imports), 'src/frame.tsx': frame })).toEqual([]);
  });

  it('is left alone when the module of the reader is loaded as a whole', () => {
    const code = `export const cells = { part: () => ${PART_MADE} };
export const boxes = import('./box');
const App = () => <><p>{cells.part()}</p></>;`;

    expect(unread({ 'src/app.tsx': app(code) })).toEqual([]);
  });

  it('is reported when only a test hands it to other code', () => {
    const code = `const App = () => ${PART_MADE};`;
    const test = `import { Part } from './part';
export const shown = { part: ${PART_MADE} };
`;
    const loose = 'export const show = (value: any) => ({ ...value.props });\n';

    expect(
      unread({ 'src/app.tsx': app(code), 'src/part.test.tsx': test, 'src/show.ts': loose }),
    ).toEqual(REPORTED);
  });

  it('counts a reader by name only for parents whose file loads it', () => {
    const tone = `export const toneOf = (value: any) => value.props.tone;
export const tones = JSON.parse('[]').map(toneOf);
`;
    const hint = (imports: string) => `import type { ReactNode } from 'react';
${imports}
export const Hint = ({ children }: { children: ReactNode }) => <p>{children}</p>;
`;
    const code = `const App = () => <Hint>${PART_MADE}</Hint>;`;
    const files = {
      'src/app.tsx': app(code, "import { Hint } from './hint';"),
      'src/tone.ts': tone,
    };

    expect(unread({ ...files, 'src/hint.tsx': hint('') })).toEqual(REPORTED);
    expect(
      unread({
        ...files,
        'src/hint.tsx': hint("export { toneOf } from './between';"),
        'src/between.ts': "export * from './tone';\n",
      }),
    ).toEqual([]);
  });
});
