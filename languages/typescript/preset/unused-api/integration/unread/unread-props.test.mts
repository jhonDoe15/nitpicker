import { describe, expect, it } from 'vitest';
import { analyzeFiles } from '../../test-support/project.mts';

type Files = Readonly<Record<string, string>>;

const PART = 'src/main/part.tsx';

function unusedProps(part: string, use: string, more: Files = {}): string[] {
  const app = `import { Part } from './part';\nexport const App = () => <>${use}</>;\n`;
  return analyzeFiles({ [PART]: part, 'src/main/app.tsx': app, ...more })
    .filter(({ rule }) => rule === 'unused-prop')
    .map(
      ({ path: file, location, symbol }) => `${file}:${String(location?.line)} ${String(symbol)}`,
    );
}

const BADGE = `type PartProps = {
  text: string;
  tone: 'info' | 'warning';
};
export function Part({ text }: PartProps) {
  return <span>{text}</span>;
}
`;
const USE = '<Part text="Late" tone="warning" />';
const FOUND = [`${PART}:3 Part.tone`];

describe('a prop that callers pass and the component never reads', () => {
  it('is reported once, where the prop is declared, with what to do', () => {
    const app = `import { Part } from './part';\nexport const App = () => <>${USE}${USE}</>;\n`;
    const findings = analyzeFiles({ [PART]: BADGE, 'src/main/app.tsx': app });

    expect(findings.map(({ rule, location }) => [rule, location?.line])).toEqual([
      ['unused-prop', 3],
    ]);
    expect(findings[0]?.message).toBe(
      'No code in `Part` reads the prop `tone`, but callers pass it. ' +
        'Remove it from the props type and from the callers, or use it. If this is intended, add ' +
        `{"rule":"unused-prop","paths":["${PART}"],"reason":"..."} ` +
        'to "exceptions" in nitpicker.config.json.',
    );
  });

  it.each([
    [
      'an interface and props that are not destructured',
      `interface PartProps {
  text: string;
  tone: string;
}
export function Part(props: PartProps) {
  return <span>{props.text}</span>;
}
`,
    ],
    [
      'an optional prop of an arrow function',
      `type PartProps = {
  text: string;
  tone?: string;
};
export const Part = ({ text }: PartProps) => <span>{text}</span>;
`,
    ],
    [
      'props destructured in the body',
      `type PartProps = {
  text: string;
  tone: string;
};
export function Part(props: PartProps) {
  const { text } = props;
  return <span>{text}</span>;
}
`,
    ],
    [
      'a component in memo',
      `import { memo } from 'react';
type PartProps = { text: string } & {
  tone: string };
export const Part = memo(function Part({ text }: PartProps) {
  return <span>{text}</span>;
});
`,
    ],
  ])('is reported for %s', (_form, part) => {
    expect(unusedProps(part, USE)).toEqual(FOUND);
  });
});

describe('a prop that the component may still read', () => {
  it.each([
    ['the rest goes on', '({ text, ...rest }: PartProps)', '<b {...rest}>{text}</b>'],
    ['all props go on', '(props: PartProps)', '<Inner {...props} />'],
    ['a function gets all props', '(props: PartProps)', '<b>{label(props)}</b>'],
    ['it is read by a computed name', '(props: PartProps)', '<b>{props[pick()]}</b>'],
    ['it is read in a condition', '({ text, tone }: PartProps)', '<b>{tone ? text : null}</b>'],
    ['it is read under another name', '({ tone: look }: PartProps)', '<b>{look}</b>'],
  ])('is left alone when %s', (_reason, parameters, body) => {
    const part = `type PartProps = { text: string; tone: string };
const label = (props: PartProps): string => props.text + props.tone;
const pick = (): 'text' | 'tone' => (Date.now() > 1 ? 'text' : 'tone');
export function Inner({ text, tone }: PartProps) { return <i title={tone}>{text}</i>; }
export function Part${parameters} {
  return ${body};
}
`;

    expect(unusedProps(part, USE)).toEqual([]);
  });

  it('is left alone when another component of the same type reads it', () => {
    const more = {
      'src/main/props.ts': 'export type ItemProps = { text: string; tone: string };\n',
      'src/main/row.tsx': `import type { ItemProps } from './props';
export function Row({ text, tone }: ItemProps) { return <p title={tone}>{text}</p>; }
`,
      'src/main/list.tsx': `import { Row } from './row';
export const List = () => <Row text="a" tone="b" />;
`,
    };
    const part = `import type { ItemProps } from './props';
export function Part({ text }: ItemProps) { return <b>{text}</b>; }
`;

    expect(unusedProps(part, USE, more)).toEqual([]);
  });

  it('is left alone when the component has to fit a table of components', () => {
    const part = `import type { ComponentType } from 'react';
type PartProps = { text: string; tone: string };
export function Part({ text }: PartProps) { return <b>{text}</b>; }
function Loud({ text, tone }: PartProps) { return <b title={tone}>{text}</b>; }
export const PARTS: Record<string, ComponentType<PartProps>> = { plain: Part, loud: Loud };
`;

    expect(unusedProps(part, USE)).toEqual([]);
  });

  it('is left alone when it is destructured, because no-unused-vars reports the name', () => {
    const part = `type PartProps = { text: string; tone: string };
export function Part({ text, tone }: PartProps) { return <b>{text}</b>; }
`;

    expect(unusedProps(part, USE)).toEqual([]);
  });

  it('is left alone for children and key', () => {
    const part = `import type { ReactNode } from 'react';
type PartProps = { text: string; key?: string; children?: ReactNode };
export function Part({ text }: PartProps) { return <b>{text}</b>; }
`;

    expect(unusedProps(part, '<Part key="a" text="b">more</Part>')).toEqual([]);
  });
});

it('gives one finding for a prop that is neither passed nor read', () => {
  const part = `type PartProps = {
  text: string;
  tone?: string;
};
export function Part({ text }: PartProps) { return <b>{text}</b>; }
`;

  expect(unusedProps(part, '<Part text="a" />')).toEqual(FOUND);
});
