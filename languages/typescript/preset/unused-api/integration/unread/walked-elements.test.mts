import { describe, expect, it } from 'vitest';
import { analyzeFiles, summarize } from '../../test-support/project.mts';

type Sources = Readonly<Record<string, string>>;

const PART = `type Props = { label: string; tone: string };
export const Part = ({ label }: Props) => <b>{label}</b>;
`;
const PART_MADE = '<Part label="a" tone={String(1)} />';
const TONE = `export const Tone = ({ children }: { children?: any }) => <i title={children?.props?.tone} />;
`;
const REPORTED = ['unused-prop src/part.tsx Part.tone'];

/** `code` declares `App`, beside a reader of the prop that gets another element. */
function unread(code: string, files: Sources = {}): string[] {
  const app = `import * as React from 'react';
import { Part } from './part';
import { Tone } from './tone';
${code}
export const root = <><Tone><b /></Tone><App /></>;
`;
  const all = { 'src/part.tsx': PART, 'src/tone.tsx': TONE, 'src/app.tsx': app, ...files };
  return summarize(analyzeFiles(all)).filter((line) => line.endsWith('Part.tone'));
}

/** An `App` that fills lists of elements and shows the tone of each. */
function filled(code: string): string {
  return `const App = () => {
  const [all, other]: [any[], any[]] = [[], []];
  const by: Record<string, any[]> = { a: [], b: [] };
  ${code}
};`;
}

const SHOWN = 'map((one: any) => <b title={one.props.tone} />)';

describe('code that walks down through elements', () => {
  it.each([
    [
      'a function that calls itself',
      'const walk = (el: any): any => el.props.tone ?? walk(el.props.children);',
    ],
    [
      'a function that calls itself for each child',
      'const walk = (el: any): any => el.props.tone ?? React.Children.map(el.props.children, (one: any) => walk(one));',
    ],
    [
      'two functions that call each other',
      `function walk(el: any): any { return el.props.tone ?? next(el.props.children); }
function next(el: any): any { return walk(el); }`,
    ],
    [
      'a list that is filled again',
      `const walk = (first: any): any[] => {
  const [pending, found]: [any[], any[]] = [[], []];
  pending.push(first);
  while (pending.length > 0) {
    const one = pending.pop();
    found.push(one.props.tone);
    pending.push(...React.Children.toArray(one.props.children));
  }
  return found;
};`,
    ],
    [
      'a loop',
      `const walk = (first: any): any => {
  let one = first;
  while (one.props.children) one = one.props.children;
  return one.props.tone;
};`,
    ],
  ])('reads an element further inside by %s', (_name, walk) => {
    const code = `${walk}
const Walk = ({ children }: any) => <p title={walk(children)} />;
const App = () => <Walk><div><p>${PART_MADE}</p></div></Walk>;`;

    expect(unread(code)).toEqual([]);
  });

  it('reads an element further inside as a component that renders itself', () => {
    const code = `const Walk = ({ children }: any): any =>
  children.props.tone ? <p title={children.props.tone} /> : <Walk>{children.props.children}</Walk>;
const App = () => <Walk><div>${PART_MADE}</div></Walk>;`;

    expect(unread(code)).toEqual([]);
  });

  it('reads the children of a fragment that it opens', () => {
    const open = 'children.type === React.Fragment ? children.props.children : children';
    const reader = `const Open = ({ children }: any) => {
  const inner = ${open};
  return <p title={inner.props.tone} />;
};`;

    expect(unread(`${reader}\nconst App = () => <Open><>${PART_MADE}</></Open>;`)).toEqual([]);
    expect(
      unread(
        `${reader}\nconst App = () => <Open><React.Fragment>${PART_MADE}</React.Fragment></Open>;`,
      ),
    ).toEqual([]);
  });

  it('reads nothing deeper than it goes', () => {
    const code = `const Deep = ({ children }: any) => <p title={children.props.children.props.tone} />;
const App = () => <Deep><div><p>${PART_MADE}</p></div></Deep>;`;

    expect(unread(code)).toEqual(REPORTED);
  });

  it('is followed in a time that does not double with every step', () => {
    const steps = Array.from({ length: 24 }, (_, at) => {
      const [from, to] = [String(at), String(at + 1)];
      return `const a${to} = Date.now() ? a${from}.props.children : a${from}.props.icon;`;
    });
    const code = `const Steps = ({ children }: any) => {
  const a0 = children;
  ${steps.join('\n  ')}
  return <p title={a24.props.tone} />;
};
const App = () => <><Steps><b /></Steps>${PART_MADE}</>;`;
    const start = performance.now();

    expect(unread(code)).toEqual(REPORTED);
    expect(performance.now() - start).toBeLessThan(10_000);
  });
});

describe('a value without a type that also has members no element has', () => {
  it.each([
    [
      'another member first',
      `const Show = ({ items }: any) => items.map((one: any) => (one.text ? one.text : <b title={one.props.tone} />));
const App = () => <Show items={[{ text: 'a' }, ${PART_MADE}]} />;`,
    ],
    [
      'another member taken out beside the props',
      `const show = (one: any) => { const { props, text } = one; return text ?? props.tone; };
const App = () => <p title={show(${PART_MADE})} />;`,
    ],
    [
      'the same name in an inner function',
      `const Show = ({ one, rows }: any) => <p title={one.props.tone}>{rows.map((one: any) => one.id)}</p>;
const App = () => <Show one={${PART_MADE}} rows={[]} />;`,
    ],
    [
      'a type parameter',
      `const show = <T,>(one: T) => (one as any).props.tone;
const App = () => <p title={show(${PART_MADE})} />;`,
    ],
    [
      'a function whose name starts with a capital letter',
      `const Label = ({ props }: any) => props.tone;
const App = () => <p title={Label(${PART_MADE})} />;`,
    ],
  ])('is an element when one gets there: %s', (_name, code) => {
    expect(unread(code)).toEqual([]);
  });

  it('is no element when none gets there', () => {
    const code = `const Show = ({ items }: any) => items.map((one: any) => (one.text ?? <b title={one.props.tone} />));
const App = () => <><Show items={[{ text: 'a' }]} /><p>${PART_MADE}</p></>;`;

    expect(unread(code)).toEqual(REPORTED);
  });
});

describe('a list that is filled later', () => {
  it.each([
    [
      'one of two lists',
      `(Date.now() ? all : other).push(${PART_MADE}); return <>{all.${SHOWN}}</>;`,
    ],
    [
      'a list by another name',
      `const at = by.a; at.push(${PART_MADE}); return <>{by.a.${SHOWN}}</>;`,
    ],
    [
      'a list that is made when it is missing',
      `(by.a ||= []).push(${PART_MADE}); return <>{by.a.${SHOWN}}</>;`,
    ],
    [
      'each list of a list',
      `for (const row of [all]) row.push(${PART_MADE}); return <>{all.${SHOWN}}</>;`,
    ],
    [
      'a list given to another variable',
      `let at: any[]; at = all; at.push(${PART_MADE});\nreturn <>{all.${SHOWN}}</>;`,
    ],
    ['a list taken apart', `const { a } = by; a.push(${PART_MADE}); return <>{by.a.${SHOWN}}</>;`],
  ])('has the element: %s', (_name, code) => {
    expect(unread(filled(code))).toEqual([]);
  });

  it.each([
    ['found', 'cols.find((col) => col.key)!.icon = MADE;'],
    ['found and kept in a variable', 'const col = cols.find((one) => one.key)!; col.icon = MADE;'],
    ['the last one', 'cols.at(-1)!.icon = MADE;'],
    ['each of some', 'cols.filter((col) => col.key).forEach((col) => { col.icon = MADE; });'],
    ['changed by the test itself', 'cols.filter((col) => { col.icon = MADE; return true; });'],
    ['by a key worked out at run time', "for (const key of ['icon']) cols[0][key] = MADE;"],
    ['kept in another object', 'const kept = { first: cols[0] }; kept.first.icon = MADE;'],
    ['kept in another list', 'const kept = [cols[0]]; kept[0].icon = MADE;'],
    ['given in an object', 'fill({ one: cols[0] });'],
    ['given to a function of an object', 'kit.fill(cols[0]);'],
    ['by its definition', "Object.defineProperty(cols[0], 'icon', { value: MADE });"],
  ])('gives an entry of a list the element: %s', (_name, change) => {
    const code = `const fill = ({ one }: any) => { one.icon = ${PART_MADE}; };
const kit = { fill: (one: any) => { one.icon = ${PART_MADE}; } };
const App = () => {
  const cols: any[] = [{ key: 'a' }];
  ${change.replace('MADE', PART_MADE)}
  return <>{cols.map((col) => <Tone>{col.icon}</Tone>)}</>;
};`;

    expect(unread(code)).toEqual([]);
  });

  it('gives no element to the entries of another list', () => {
    const code = `const App = () => {
  const [cols, rows]: [any[], any[]] = [[{}], [{}]];
  rows.find(Boolean).icon = ${PART_MADE};
  return <>{cols.map((col) => <Tone>{col.icon}</Tone>)}{rows[0].icon}</>;
};`;

    expect(unread(code)).toEqual(REPORTED);
  });

  it('has no element that another list of the object gets', () => {
    const code = `by.b.push(${PART_MADE}); return <>{by.b}{by.a.${SHOWN}}</>;`;

    expect(unread(filled(code))).toEqual(REPORTED);
  });
});

describe('a value that another file changes', () => {
  const STORE = `export const config: { icon: any; other: any } = { icon: <b />, other: null };
export const plugins: any[] = [];
export const Low = () => <p title={config.icon.props.tone}>{plugins.${SHOWN}}</p>;
`;

  it.each([
    ['a member of an object', `config.icon = ${PART_MADE};`],
    ['an entry of a list', `plugins.push(${PART_MADE});`],
    ['an object that is filled', `Object.assign(config, { icon: ${PART_MADE} });`],
    [
      'an object that a function fills',
      `const fill = (one: any) => { one.icon = ${PART_MADE}; };\nfill(config);`,
    ],
    ['a member through the whole module', `store.config.icon = ${PART_MADE};`],
  ])('has the element: %s', (_name, change) => {
    const code = `import * as store from './store';
import { config, Low, plugins } from './store';
${change}
const App = () => <Low />;`;

    expect(unread(code, { 'src/store.tsx': STORE })).toEqual([]);
  });

  it('does not have it in another member', () => {
    const code = `import { config, Low } from './store';
config.other = ${PART_MADE};
const App = () => <Low />;`;

    expect(unread(code, { 'src/store.tsx': STORE })).toEqual(REPORTED);
  });
});

describe('a prop or value that no tag gives', () => {
  const SLOT = 'const Slot = ({ icon }: { icon?: any }) => <p title={icon?.props.tone} />;';

  it.each([
    [
      'cloneElement of a tag',
      `${SLOT}\nconst App = () => React.cloneElement(<Slot />, { icon: ${PART_MADE} });`,
    ],
    [
      'cloneElement of the children',
      `${SLOT}
const Give = ({ children }: any) => React.cloneElement(children, { icon: ${PART_MADE} });
const App = () => <Give><Slot /></Give>;`,
    ],
    [
      'cloneElement by the name of its import',
      `import { cloneElement as copy } from 'react';
${SLOT}
const App = () => copy(<Slot />, { icon: ${PART_MADE} });`,
    ],
    [
      'cloneElement taken from React',
      `const { cloneElement: copy } = React;
${SLOT}
const App = () => copy(<Slot />, { icon: ${PART_MADE} });`,
    ],
    [
      'cloneElement in a variable',
      `const copy = React.cloneElement;
${SLOT}
const App = () => copy(<Slot />, { icon: ${PART_MADE} });`,
    ],
    [
      'new children of cloneElement',
      `const App = () => React.cloneElement(<Tone />, {}, ${PART_MADE});`,
    ],
    [
      'defaultProps of a class',
      `class App extends React.Component<{ icon?: any }> {
  static defaultProps = { icon: ${PART_MADE} };
  render() { return <p title={this.props.icon.props.tone} />; }
}`,
    ],
    [
      'the default value of a parameter',
      `const tone = (one: any = ${PART_MADE}) => one.props.tone;
const App = () => <p title={tone()} />;`,
    ],
    [
      'a getter',
      `const kit = { get icon() { return ${PART_MADE}; } };
const App = () => <Tone>{kit.icon}</Tone>;`,
    ],
    [
      'a list taken apart by an assignment',
      `const App = () => { let a: any; [a] = [${PART_MADE}]; return <p title={a.props.tone} />; };`,
    ],
    [
      'a caught value',
      `const App = () => { try { throw ${PART_MADE}; } catch (one: any) { return <p title={one.props.tone} />; } };`,
    ],
    [
      'an object whose type does not name it',
      `const Give = ({ rest }: { rest: { id?: string } }) => {
  const all = { ...rest } as any;
  return all.one.props.tone;
};
const App = () => <Give rest={{ one: ${PART_MADE} } as object} />;`,
    ],
  ])('is read all the same: %s', (_name, code) => {
    expect(unread(code)).toEqual([]);
  });

  it('is not read when cloneElement gives it to another component', () => {
    const code = `${SLOT}
const Plain = ({ icon }: { icon?: any }) => <p>{icon}</p>;
const App = () => <><Slot icon={<b />} />{React.cloneElement(<Plain />, { icon: ${PART_MADE} })}</>;`;

    expect(unread(code)).toEqual(REPORTED);
  });
});

describe('a list of elements that may be missing', () => {
  const GIVEN = `<Box>{all.get('a')}</Box>`;

  it.each([
    ['of anything', 'any[]', `[${PART_MADE}]`, GIVEN],
    ['of nodes', 'React.ReactNode[]', `[${PART_MADE}]`, GIVEN],
    ['a set', 'Set<React.ReactNode>', `new Set([${PART_MADE}])`, GIVEN],
    ['an optional prop', 'React.ReactElement[]', `[${PART_MADE}]`, `<Show all={all.get('a')} />`],
  ])('may lead to the element: %s', (_name, type, list, shown) => {
    const code = `const Box = ({ children }: { children?: any }) => <i {...children.props} />;
const Show = ({ all }: { all?: React.ReactElement[] | undefined }) => <Box>{all}</Box>;
const App = () => {
  const all = new Map<string, ${type}>();
  all.set('a', ${list});
  return ${shown};
};`;

    expect(unread(code)).toEqual([]);
  });

  it('does not lead to it when the entries are texts', () => {
    const code = `const App = () => {
  const all = new Map<string, string>();
  return <><Tone>{all.get('a')}</Tone>${PART_MADE}</>;
};`;

    expect(unread(code)).toEqual(REPORTED);
  });
});

describe('a function called render', () => {
  const READER = '(one: any) => <p title={one.props.tone} />';

  it.each([
    ['a prop', `const Give = ({ render }: any) => render(${PART_MADE});`],
    ['a prop that may be missing', `const Give = ({ render }: any) => render?.(${PART_MADE});`],
    ['a member of the props', `const Give = (props: any) => props.render(${PART_MADE});`],
    [
      'a prop of a class',
      `class Give extends React.Component<any> { render() { return this.props.render(${PART_MADE}); } }`,
    ],
  ])('may read the element when it is given: %s', (_name, give) => {
    const code = `${give}\nconst App = () => <Give render={${READER}} />;`;

    expect(unread(code)).toEqual([]);
  });

  it.each([
    ['the function', 'render'],
    ['a method', 'createRoot(1).render'],
    ['a method of a variable', 'at.render'],
  ])('only shows the element when a library has it: %s', (_name, render) => {
    const code = `import { createRoot, render } from './library';
const App = () => { const at = createRoot(1); ${render}(${PART_MADE}); return <Tone>{at.icon}</Tone>; };`;
    const library = `export declare const render: (shown: unknown) => void;
export declare const createRoot: (node: unknown) => { icon: any; render(shown: unknown): void };
`;

    expect(unread(code, { 'src/library.d.ts': library })).toEqual(REPORTED);
  });
});
