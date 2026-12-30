import { describe, expect, it } from 'vitest';
import { compilerFindings } from '../test-support/compiler-findings.mts';

function ruleSymbols(files: Readonly<Record<string, string>>): string[] {
  return compilerFindings(files).map(({ rule, symbol }) => `${rule} ${String(symbol)}`);
}

const WIDGETS = `import { memo } from 'react';
type Props = { label: string; tone?: string; size?: number };
export function Button({ label }: Props) { return <button>{label}</button>; }
export const Tag = memo(function Tag(props: { title?: string; hint?: string }) { return <i>{props.title}</i>; });
`;

const USES = `import * as widgets from './widgets';
import { Button, Tag } from './widgets';
export const a = <Button label="a" {...{ tone: 'x' }} />;
export const b = <Button label="b">text</Button>;
export const c = <Tag title="t">   </Tag>;
export const d = <widgets.Button label="d">{'x'}</widgets.Button>;
`;

const RUNNERS = `type Options = { retries?: number; label?: string };
export function run(options: Options) { return options.retries; }
export function pick(config: { a?: number; b?: number } | { a?: string; c?: number }) { return config; }
export function helper(value: number) { return value; }
`;

const CALLS = `import * as api from './runners';
import { run, pick } from './runners';
const base = { retries: 1 };
run({ ...base });
run(({ label: 'x' }) as { label: string });
pick({ a: 1 });
api.run({ retries: 2 });
api.helper(1);
`;

const OTHER = 'export function other(options: { x?: number }) { return options; }\n';

const NAMESPACES = `import * as others from './other';
export const everything = others;
`;

const REEXPORT = "export { helper } from './runners';\n";

describe('unused API analysis by the JavaScript compiler', () => {
  it('names the props no element passes, through spreads, children and namespaces', () => {
    expect(ruleSymbols({ 'src/widgets.tsx': WIDGETS, 'src/uses.tsx': USES })).toEqual([
      'unused-prop Button.size',
      'unused-prop Tag.hint',
    ]);
  });

  it('counts a component that escapes as passed everything', () => {
    const escapes = `import { Button } from './widgets';
export const registry = { Button };
export const bound = Button.bind(null, { label: 'x' });
`;

    expect(ruleSymbols({ 'src/widgets.tsx': WIDGETS, 'src/escapes.tsx': escapes })).toEqual([]);
  });

  it('names the options no call passes, in unions and through casts and namespaces', () => {
    expect(
      ruleSymbols({
        'src/runners.ts': RUNNERS,
        'src/calls.ts': CALLS,
        'src/script.ts': 'function local(options: { a?: number }) { return options; }\n',
        'src/other.ts': OTHER,
        'src/namespaces.ts': NAMESPACES,
        'src/index.ts': REEXPORT,
      }),
    ).toEqual(['unused-option pick.b', 'unused-option pick.c']);
  });
});
