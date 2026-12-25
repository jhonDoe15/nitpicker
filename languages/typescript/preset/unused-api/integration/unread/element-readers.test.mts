import { describe, expect, it } from 'vitest';
import { analyzeFiles, summarize } from '../../test-support/project.mts';

const PART = `type Props = { label: string; tone: string };
export const Part = ({ label }: Props) => <b>{label}</b>;
`;
const PAIR = 'label="a" tone="b"';
const VALUE = 'label="a" tone={String(1)}';

function unread(files: Readonly<Record<string, string>>): string[] {
  return summarize(analyzeFiles({ 'src/part.tsx': PART, ...files })).filter((found) =>
    found.endsWith('Part.tone'),
  );
}

function app(body: string, before = ''): Record<string, string> {
  return {
    'src/app.tsx': `import { Children, cloneElement, isValidElement, type ReactElement, type ReactNode } from 'react';
import { Part } from './part';
${before}
export const App = () => { ${body} };
export const root = <App />;
`,
  };
}

const HAND_ON = `type Kids = { children: ReactElement<Record<string, unknown>> };
const Box = ({ children }: Kids) => <i {...children.props} />;
const Plain = ({ children }: { children: ReactNode }) => <p>{children}</p>;`;

describe('a prop that the component never reads, in a project that hands on the props of elements', () => {
  it.each([
    ['another component does it', `return <><Box><b /></Box><Plain><Part ${PAIR} /></Plain></>;`],
    ['no component is around it', `return <><Box><b /></Box><div><Part ${PAIR} /></div></>;`],
  ])('is reported when %s', (_name, body) => {
    expect(unread(app(body, HAND_ON))).toEqual(['unused-prop src/part.tsx Part.tone']);
  });

  it.each([
    ['its parent does it', `return <Box><Part ${PAIR} /></Box>;`],
    ['a component further out does it', `return <Box><div><Part ${PAIR} /></div></Box>;`],
    ['a list gives it to that parent', `return <Box>{[1].map(() => <Part ${PAIR} />)}</Box>;`],
    ['a variable holds the element', `const part = <Part ${PAIR} />; return <Box>{part}</Box>;`],
  ])('is left alone when %s', (_name, body) => {
    expect(unread(app(body, HAND_ON))).toEqual([]);
  });

  it('is left alone below any component of the project when a helper does it', () => {
    const helper = `const given = (element: ReactElement<Record<string, unknown>>) => Object.entries(element.props);
const Plain = ({ children }: { children: ReactElement<Record<string, unknown>> }) => <p>{given(children).length}</p>;`;

    expect(unread(app(`return <Plain><Part ${PAIR} /></Plain>;`, helper))).toEqual([]);
    expect(unread(app(`return <><Plain><b /></Plain><Part ${PAIR} /></>;`, helper))).toHaveLength(
      1,
    );
  });

  it('is left alone when a variable that holds the props of an element reads it', () => {
    const reader = `const Tabs = ({ children }: { children: ReactElement<{ tone: string }> }) => {
  const given = children.props;
  const same = given;
  return <p>{same.tone}</p>;
};`;

    expect(unread(app(`return <Tabs><Part ${VALUE} /></Tabs>;`, reader))).toEqual([]);
  });

  it.each([
    ['a variable', '{ const { props } = children; return <p>{props.tone}</p>; }'],
    ['a pattern', '{ const { props: { tone } } = children; return <p>{tone}</p>; }'],
    ['a renamed variable', '{ const { props: given } = children; return <p>{given.tone}</p>; }'],
    ['a parameter', '<p>{[children].map(({ props }) => props.tone)}</p>'],
    ['a name in brackets', "<p>{children['props'].tone}</p>"],
  ])('is left alone when %s takes the props out of the element', (_name, body) => {
    const reader = `const Tabs = ({ children }: { children: ReactElement<{ tone: string }> }) => ${body};`;

    expect(unread(app(`return <Tabs><Part ${VALUE} /></Tabs>;`, reader))).toEqual([]);
  });

  it('is reported when a pattern takes other props, or the rest of its own', () => {
    const reader = `const Tabs = ({ children }: { children: ReactElement<{ size: string }> }) => {
  const { props } = children; return <p>{props.size}</p>; };
const Row = ({ id, ...props }: { id: string; title: string }) => <p id={id} {...props} />;`;
    const body = `return <><Tabs><Part ${VALUE} /></Tabs><Row id="a" title="b" /></>;`;

    expect(unread(app(body, reader))).toHaveLength(1);
  });

  it('is reported when the parent only gives the element its own props again', () => {
    const cloning = `const Tabs = ({ children }: { children: ReactElement<{ id: string }> }) => (
  <p>{Children.map(children, (child) =>
    isValidElement(child) ? cloneElement(child, { ...child.props, id: 'x' }) : child)}</p>
);`;

    expect(unread(app(`return <Tabs><Part ${VALUE} /></Tabs>;`, cloning))).toHaveLength(1);
  });
});

describe('a prop that the component never reads, below a component of a library', () => {
  const LIBRARY = "import { Presence } from 'motion';";

  it('is left alone when it is written as a marker for that parent', () => {
    expect(unread(app(`return <Presence><Part ${PAIR} /></Presence>;`, LIBRARY))).toEqual([]);
    expect(
      unread(app(`return <Presence><><Part label="a" tone={'b'} /></></Presence>;`, LIBRARY)),
    ).toEqual([]);
  });

  it('is left alone when a constant is the marker', () => {
    const constant = `${LIBRARY}\nconst EXIT_DELAY = 'b';`;

    expect(
      unread(app(`return <Presence><Part label="a" tone={EXIT_DELAY} /></Presence>;`, constant)),
    ).toEqual([]);
  });

  it('is reported when a value is worked out for the component', () => {
    expect(unread(app(`return <Presence><Part ${VALUE} /></Presence>;`, LIBRARY))).toHaveLength(1);
  });
});

describe('a component that hands on its own props', () => {
  it.each([
    ['to an element it copies', 'cloneElement(<b />, { ...props })'],
    ['through a variable', '<b {...own} />'],
    ['through variables that name each other', '<b title={again.tone} />'],
  ])('reads them all or the one it names: %s', (_name, rendered) => {
    const part = `import { cloneElement } from 'react';
type Props = { label: string; tone: string };
export const Part = (props: Props) => { const own = props; const again = own; return ${rendered}; };
`;

    expect(unread({ 'src/part.tsx': part, ...app(`return <Part ${PAIR} />;`) })).toEqual([]);
  });

  it('is followed through a long chain of variables without waiting', () => {
    const chain = Array.from(
      { length: 200 },
      (_, at) => `const p${String(at + 1)} = p${String(at)};`,
    );
    const part = `type Props = { label: string; tone: string };
export const Part = (p0: Props) => { ${chain.join(' ')} return <b>{p200.label}</b>; };
`;

    expect(unread({ 'src/part.tsx': part, ...app(`return <Part ${PAIR} />;`) })).toEqual([]);
  });
});
