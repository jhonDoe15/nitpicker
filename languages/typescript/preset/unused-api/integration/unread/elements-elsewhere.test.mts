import { describe, expect, it } from 'vitest';
import { analyzeFiles, summarize } from '../../test-support/project.mts';

type Sources = Readonly<Record<string, string>>;

const PART_MADE = '<Part label="a" tone={String(1)} />';
const FIXED = '<Part label="a" tone="warm" />';
const REPORTED = ['unused-prop src/part.tsx Part.tone'];
const LIBRARY = 'vendor/node_modules/frames';

const FILES: Sources = {
  'src/part.tsx': `type Props = { label: string; tone: string };
export const Part = ({ label }: Props) => <b>{label}</b>;
`,
  'src/box.tsx': `import type { ReactElement, ReactNode } from 'react';
export const Box = ({ children }: { children: ReactNode }) => <i {...(children as ReactElement<object>).props} />;
`,
  'src/screen.tsx': `import { Component, type ReactNode } from 'react';
export abstract class Screen extends Component<{ id: string }> {
  abstract view(): ReactNode;
  render() { return <main id={this.props.id}>{this.view()}</main>; }
}
`,
  'src/styled.ts': `import type { ComponentType, ReactNode } from 'react';
type Styled = ComponentType<{ as?: unknown; children?: ReactNode }>;
type Style = ((text: TemplateStringsArray) => Styled) & { attrs: (given: object) => Style };
declare const make: { div: Style } & ((base: unknown) => Style);
export const styled = make;
`,
};

const boxed = {
  'src/boxed.tsx': `import { Component, type ReactNode } from 'react';
import { Box } from './box';
export abstract class Boxed extends Component<{ id: string }> {
  abstract view(): ReactNode;
  render() { return <Box>{this.view()}</Box>; }
}
`,
};

const loose = {
  'src/loose.ts': 'export const show = (value: any) => JSON.stringify({ ...value.props });\n',
};

function library(code: string | undefined): Sources {
  return {
    [`${LIBRARY}/package.json`]: '{ "name": "frames", "types": "index.d.ts", "main": "index.js" }',
    [`${LIBRARY}/index.d.ts`]: `import type { Component, ComponentType, ReactNode } from 'react';
export declare const Frame: ComponentType<{ all?: ReactNode; children?: ReactNode }>;
export declare class Page<P> extends Component<P> {}
`,
    ...(code === undefined ? {} : { [`${LIBRARY}/index.js`]: code }),
  };
}

function unread(code: string, files: Sources = {}): string[] {
  const app = `import type { ReactElement, ReactNode } from 'react';
import { Box } from './box';
import { Part } from './part';
import { Screen } from './screen';
import { styled } from './styled';
import { Frame, Page } from '../vendor/node_modules/frames';
${code}
export const root = <App id="a" />;
`;
  const vendor = Object.keys(files).some((name) => name.startsWith(LIBRARY));
  const all = {
    ...(vendor ? {} : library('exports.Frame = null;')),
    ...FILES,
    'src/app.tsx': app,
    ...files,
  };
  return summarize(analyzeFiles(all)).filter((line) => line.endsWith('Part.tone'));
}

describe('an element that a class or an object gives back', () => {
  it.each([
    [
      'a base class in another file renders it',
      `class App extends Screen { view() { return ${PART_MADE}; } }`,
    ],
    [
      'another method hands it to the base class',
      `class App extends Screen { part = () => ${PART_MADE}; view() { return this.part(); } }`,
    ],
    [
      'a function in an object is called by its key',
      `const steps: Record<string, () => ReactNode> = { a: () => ${PART_MADE}, b: () => null };
const App = ({ id }: { id: string }) => <main>{steps[id]?.()}</main>;`,
    ],
    [
      'the functions of an object are filtered first',
      `const isDefined = <T,>(value: T | undefined): value is T => value !== undefined;
const steps: Record<string, (() => ReactNode) | undefined> = { a: () => ${PART_MADE} };
const App = ({ id }: { id: string }) => {
  const shown = [id, 'b'].filter((key) => isDefined(steps[key])).map((key) => steps[key]).filter(isDefined);
  const step = shown[0];
  return <main>{step?.()}</main>;
};`,
    ],
  ])('is reported when %s', (_name, code) => {
    expect(unread(code, loose)).toEqual(REPORTED);
  });

  it('is reported when a function with a fixed value goes to other code', () => {
    const code = `const App = ({ id }: { id: string }) => <main id={id}>{JSON.parse('[]')
  .map({ cell: () => ${FIXED} })}</main>;`;

    expect(unread(code)).toEqual(REPORTED);
  });

  it.each([
    [
      'a base class gives it to a reader',
      `import { Boxed } from './boxed';
class App extends Boxed { view() { return ${PART_MADE}; } }`,
    ],
    [
      'a class from a library may call the method',
      `class App extends Page<{ id: string }> { view() { return ${PART_MADE}; } }`,
    ],
    [
      'code that is not followed gets the method',
      `class App extends Screen {
  part = () => ${PART_MADE};
  view() { return JSON.stringify({ id: this.part }); }
}`,
    ],
    [
      'the object goes to code that is not followed',
      `const steps = { a: () => ${PART_MADE} };
const App = ({ id }: { id: string }) => <main id={id}>{JSON.stringify(steps)}</main>;`,
    ],
    [
      'a context hands it to any component below',
      `declare const Slot: { Provider: (props: { value: ReactNode }) => null };
const App = ({ id }: { id: string }) => { const part = ${PART_MADE};
  return <main id={id}><Slot.Provider value={part} /></main>; };`,
    ],
    [
      'a method is taken from the class by its name',
      `class App extends Screen {
  part = () => ${PART_MADE};
  view() { const { part } = this; return <>{this.part()}{JSON.parse(String(part))}</>; }
}`,
    ],
    [
      'a function that tests it reads all its props',
      `const isWarm = (part: any) => 'warm' in { ...part.props };
const App = ({ id }: { id: string }) => {
  const part = ${PART_MADE}; return <main id={id}>{isWarm(part) && part}</main>; };`,
    ],
  ])('is left alone when %s', (_name, code) => {
    expect(unread(code, { ...boxed, ...loose })).toEqual([]);
  });
});

describe('a reader that finds the element in an object', () => {
  it.each([
    [
      'by its name',
      `const kit = { part: ${PART_MADE}, other: <b /> };
const App = ({ id }: { id: string }) => <main id={id}><Box>{kit.part}</Box></main>;`,
    ],
    [
      'by a key',
      `const kit: Record<string, ReactNode> = { part: ${PART_MADE} };
const App = ({ id }: { id: string }) => <Box>{kit[id]}</Box>;`,
    ],
    [
      'inside another object',
      `const part = ${PART_MADE}; const kit = { inner: { part } };
const App = ({ id }: { id: string }) => <main id={id}><Box>{kit.inner.part}</Box></main>;`,
    ],
    [
      'in an object it spreads',
      `const first = { part: ${PART_MADE} }; const kit = { ...first, other: <b /> };
const App = ({ id }: { id: string }) => <main id={id}><Box>{kit.part}</Box></main>;`,
    ],
    [
      'in a list of objects',
      `const tabs = ['a'].map((key) => ({ key, part: ${PART_MADE} }));
const App = ({ id }: { id: string }) => <main id={id}><Box>{tabs[0]?.part}</Box></main>;`,
    ],
    [
      'by taking the object apart',
      `const tabs = [{ key: 'a', part: ${PART_MADE} }];
const App = ({ id }: { id: string }) => <main id={id}>{
  tabs.map(({ key, part }) => <Box key={key}>{part}</Box>)}</main>;`,
    ],
    [
      'after it was put there',
      `const kit: { part?: ReactNode } = {}; kit.part = ${PART_MADE};
const App = ({ id }: { id: string }) => <main id={id}><Box>{kit.part}</Box></main>;`,
    ],
    [
      'after it was assigned to the object',
      `const kit: { part?: ReactNode } = {}; Object.assign(kit, { part: ${PART_MADE} });
const App = ({ id }: { id: string }) => <main id={id}><Box>{kit.part}</Box></main>;`,
    ],
    [
      'after it was added to a list inside',
      `const kit: { all: ReactNode[] } = { all: [] }; kit.all.push(${PART_MADE});
const App = ({ id }: { id: string }) => <main id={id}><Box>{kit.all[0]}</Box></main>;`,
    ],
    [
      'in what a method of the base class gives back',
      `class First extends Screen { view(): ReactElement<object> { return ${PART_MADE}; } }
class App extends First { override view() { return <i {...super.view().props} />; } }`,
    ],
  ])('keeps it silent %s', (_name, code) => {
    expect(unread(code)).toEqual([]);
  });
});

describe('a fixed value below a parent', () => {
  const inside = (tag: string, code = '') => `${code}
const App = ({ id }: { id: string }) => <main id={id}><${tag}>${FIXED}</${tag}></main>;`;

  it.each([
    ['only styles a tag', inside('Wide', 'const Wide = styled.div`color: red`;'), 'tone'],
    [
      'styles such a parent',
      inside('Wide', 'const Low = styled.div`a`; const Wide = styled(Low)`b`;'),
      'tone',
    ],
    ['is from a library that never names the prop', inside('Frame'), 'exports.Frame = null;'],
  ])('is reported when the parent %s', (_name, code, vendor) => {
    expect(unread(code, library(vendor))).toEqual(REPORTED);
  });

  it.each([
    ['is from a library that names the prop', inside('Frame'), 'read(child.props.tone);'],
    ['is from a library without code to look at', inside('Frame'), undefined],
    [
      'styles a part of such a library',
      inside('Wide', 'const Wide = styled(Frame)`a`;'),
      'child.tone',
    ],
  ])('is left alone when the parent %s', (_name, code, vendor) => {
    expect(unread(code, library(vendor))).toEqual([]);
  });

  it('is left alone when a package that the library depends on names the prop', () => {
    const files = {
      ...library('require("panes");'),
      [`${LIBRARY}/package.json`]: '{ "name": "frames", "dependencies": { "panes": "1" } }',
      'vendor/node_modules/panes/package.json': '{ "name": "panes" }',
      'vendor/node_modules/panes/index.js': 'read(child.props.tone);',
    };

    expect(unread(inside('Frame'), files)).toEqual([]);
  });

  const parts = {
    'src/parts.tsx': `import { Part } from './part';
export const parts = () => [${FIXED}];
export const useParts = () => { const all = parts(); return all; };
`,
  };

  it.each([
    ['children', '<Frame>{parts()}</Frame>'],
    ['a prop', '<Frame all={parts()} />'],
  ])(
    'is left alone when a function of another file makes it as %s of such a parent',
    (_name, frame) => {
      const code = `import { parts } from './parts';
const App = ({ id }: { id: string }) => <main id={id}>${frame}</main>;`;

      expect(unread(code, { ...library('read(child.props.tone);'), ...parts })).toEqual([]);
      expect(unread(code, { ...library('exports.Frame = null;'), ...parts })).toEqual(REPORTED);
    },
  );

  it.each([
    ['a function', `{ make: () => [${FIXED}] }`],
    ['a method', `{ make() { return [${FIXED}]; } }`],
  ])('is left alone when %s of an exported object makes it for such a parent', (_name, kit) => {
    const code = `import { kit } from './kit';
const App = ({ id }: { id: string }) => <main id={id}><Frame all={kit.make()} /></main>;`;
    const made = {
      'src/kit.tsx': `import { Part } from './part';\nexport const kit = ${kit};\n`,
    };

    expect(unread(code, { ...library('read(child.props.tone);'), ...made })).toEqual([]);
    expect(unread(code, { ...library('exports.Frame = null;'), ...made })).toEqual(REPORTED);
  });

  it('is left alone when only the second element that a function makes has it', () => {
    const either = {
      'src/either.tsx': `import { Part } from './part';
export const either = (id: string) => (id ? ${PART_MADE} : ${FIXED});
`,
    };
    const code = `import { either } from './either';
const App = ({ id }: { id: string }) => <main id={id}><Frame>{either(id)}</Frame></main>;`;

    expect(unread(code, { ...library('read(child.props.tone);'), ...either })).toEqual([]);
  });

  it('is left alone when a module that is loaded as a whole makes it', () => {
    const code = `import * as all from './all';
const App = ({ id }: { id: string }) => <main id={id}><Frame>{all.kit.parts()}</Frame></main>;`;
    const files = { ...parts, 'src/all.ts': "export * as kit from './parts';\n" };

    expect(unread(code, { ...library('read(child.props.tone);'), ...files })).toEqual([]);
  });

  it('is left alone when the library subtracts from the prop in code without spaces', () => {
    expect(unread(inside('Frame'), library('read(e.props.tone-1);'))).toEqual([]);
  });

  it('is left alone when a function of another file hands it on to such a parent', () => {
    const code = `import { useParts } from './parts';
const App = ({ id }: { id: string }) => { const all = useParts(); return <Frame key={id}>{all}</Frame>; };`;

    expect(unread(code, { ...library('read(child.props.tone);'), ...parts })).toEqual([]);
  });

  it.each([
    ['a package it needs is missing', '"dependencies": { "panes": "1" }', []],
    [
      'a package it can do without is missing',
      '"optionalDependencies": { "panes": "1" }',
      REPORTED,
    ],
    [
      'a package it only works together with is missing',
      '"peerDependencies": { "panes": "1" }, "peerDependenciesMeta": { "panes": { "optional": true } }',
      REPORTED,
    ],
  ])('is judged by what is installed when %s', (_name, listed, found) => {
    const files = {
      ...library('exports.Frame = null;'),
      [`${LIBRARY}/package.json`]: `{ "name": "frames", "types": "index.d.ts", ${listed} }`,
    };

    expect(unread(inside('Frame'), files)).toEqual(found);
  });

  it('is left alone when an optional package or code in TypeScript names the prop', () => {
    const optional = {
      ...library('require("panes");'),
      [`${LIBRARY}/package.json`]: '{ "name": "frames", "optionalDependencies": { "panes": "1" } }',
      'vendor/node_modules/panes/package.json': '{ "name": "panes" }',
      'vendor/node_modules/panes/index.js': 'read(child.props.tone);',
    };
    const typed = {
      ...library('require("./src/frame");'),
      [`${LIBRARY}/src/frame.tsx`]: 'read(child.props.tone);',
    };

    expect(unread(inside('Frame'), optional)).toEqual([]);
    expect(unread(inside('Frame'), typed)).toEqual([]);
  });

  it.each([
    [
      'the tag',
      `const Wide = styled.div\`a\`;
const App = ({ id }: { id: string }) => <main id={id}><Wide as={Frame}>${FIXED}</Wide></main>;`,
    ],
    ['its attributes', inside('Wide', 'const Wide = styled.div.attrs({ as: Frame })`a`;')],
  ])('is left alone when a styled tag is made another component by %s', (_name, code) => {
    expect(unread(code, library('read(child.props.tone);'))).toEqual([]);
  });
});
