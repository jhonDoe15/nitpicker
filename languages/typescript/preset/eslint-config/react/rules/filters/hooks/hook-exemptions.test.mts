import type { Rule } from 'eslint';
import { Linter } from 'eslint';
import hooks from 'eslint-plugin-react-hooks';
import parser from '@typescript-eslint/parser';
import { describe, expect, it } from 'vitest';
import { ruleNamed, withReportFilter } from '../../../../typed/rule-views.mts';
import { withHookExemptions } from './hook-exemptions.mts';

const upstream = ruleNamed(hooks.rules, 'rules-of-hooks');

const byLocation = withReportFilter(upstream, () => (descriptor) => {
  const loc = 'node' in descriptor ? descriptor.node.loc : descriptor.loc;
  return loc === null || loc === undefined || !('message' in descriptor)
    ? undefined
    : { loc, message: descriptor.message };
});

function unfiltered(rule: Rule.RuleModule, code: string, filename: string): string[] {
  const linter = new Linter();
  return linter
    .verify(
      code,
      [
        {
          files: ['**/*.ts', '**/*.tsx'],
          languageOptions: { parser },
          plugins: { hooks: { rules: { 'rules-of-hooks': rule } } },
          rules: { 'hooks/rules-of-hooks': 'error' },
        },
      ],
      filename,
    )
    .map(({ message }) => message);
}

function findings(rule: Rule.RuleModule, code: string, filename: string): string[] {
  return unfiltered(withHookExemptions(rule), code, filename);
}

const STORY = 'src/button.stories.tsx';
const HOOK_REPORT = 'React Hook';
const SOURCE = 'src/button.tsx';

const exempt: [string, string, string][] = [
  [
    'a story render function',
    STORY,
    'export const Story = { render: (args: object) => { const [v] = useState(0); return <A v={v} {...args} />; } };',
  ],
  [
    'a story render method',
    STORY,
    'export const Story = meta.story({ render(args: object) { const locale = useLocale(); return <A l={locale} />; } });',
  ],
  [
    'a named story decorator',
    STORY,
    'export default { decorators: [function withTheme(Story: () => null) { useTheme(); return <Story />; }] };',
  ],
  [
    'a hook in the returned element of a story render function',
    STORY,
    'export const Story = { render: () => <A v={useX()} /> };',
  ],
  [
    'a hook returned by a story render function',
    STORY,
    'export const Story = { render: () => { return <A v={useX()} />; } };',
  ],
  [
    'a hook in the condition of a story render function',
    STORY,
    'export const Story = { render: () => { if (useFlag()) { return <A />; } return <B />; } };',
  ],
  [
    'a hook on the left of a fallback in a story render function',
    STORY,
    'export const Story = { render: () => <A v={useX() || 1} /> };',
  ],
  [
    'a hook behind a NODE_ENV guard',
    SOURCE,
    "export function useThing() { if (process.env.NODE_ENV !== 'production') { React.useDebugValue('thing'); } }",
  ],
  [
    'a hook behind a reversed NODE_ENV guard',
    SOURCE,
    "export function useThing() { if ('production' !== process.env.NODE_ENV) { useDebugValue('thing'); } }",
  ],
  [
    'a hook in a NODE_ENV guarded logical expression',
    SOURCE,
    "export function useThing() { process.env.NODE_ENV === 'development' && useDebugValue('thing'); }",
  ],
  [
    'a static use method of a class',
    SOURCE,
    'export class LazyRipple { static use() { const ripple = useLazyRef(LazyRipple.create).current; useEffect(ripple.mount, []); return ripple; } }',
  ],
  [
    'the use callback of a Playwright fixture',
    'e2e/fixtures.ts',
    'export const test = base.extend({ page: async ({ page }, use) => { await use(page); } });',
  ],
];

const kept: [string, string, string][] = [
  [
    'a conditional hook in a story render function',
    STORY,
    'export const Story = { render: (args: { flag: boolean }) => { if (args.flag) { useState(0); } return <A />; } };',
  ],
  [
    'a hook in a try block of a story render function',
    STORY,
    'export const Story = { render: () => { try { useState(0); } catch { return null; } return <A />; } };',
  ],
  [
    'a hook in a top-level helper of a story file',
    STORY,
    'function helper() { useState(0); } export const Story = { args: helper };',
  ],
  [
    'a render function outside a story file',
    SOURCE,
    'export const view = { render: () => { useState(0); return null; } };',
  ],
  [
    'a hook behind a runtime condition',
    SOURCE,
    'export function Panel(props: { flag: boolean }) { if (props.flag) { useState(0); } return null; }',
  ],
  [
    'a hook behind a NODE_ENV guard and a runtime condition',
    SOURCE,
    "export function useThing(flag: boolean) { if (flag) { if (process.env.NODE_ENV !== 'production') { useDebugValue('x'); } } }",
  ],
  [
    'a hook behind a NODE_ENV guard after an early return',
    SOURCE,
    "export function useThing(flag: boolean) { if (flag) { return; } if (process.env.NODE_ENV !== 'production') { useDebugValue('x'); } }",
  ],
  [
    'a hook in a NODE_ENV condition that is not a comparison',
    SOURCE,
    "export function useThing() { if (process.env.NODE_ENV) { useDebugValue('x'); } }",
  ],
  [
    'an instance use method of a class',
    SOURCE,
    'export class Store { use() { useEffect(() => undefined, []); } }',
  ],
  [
    'a use call that is not a fixture parameter',
    'e2e/fixtures.ts',
    "import { use } from 'react'; export const test = base.extend({ page: async ({ page }, next) => { use(page); await next(page); } });",
  ],
];

describe('react-hooks/rules-of-hooks exemptions', () => {
  it.each(exempt)('drops %s', (_name, filename, code) => {
    expect(findings(upstream, code, filename)).toStrictEqual([]);
    expect(findings(byLocation, code, filename)).toStrictEqual([]);
  });

  it.each(kept)('keeps %s', (_name, filename, code) => {
    const reported = unfiltered(upstream, code, filename);
    const starts = new Set(reported.map((message) => message.slice(0, HOOK_REPORT.length)));
    expect(starts).toStrictEqual(new Set([HOOK_REPORT]));
    expect(findings(upstream, code, filename)).toStrictEqual(reported);
    expect(findings(byLocation, code, filename)).toStrictEqual(reported);
  });

  it('keeps a replayed report whose position lies outside the file', () => {
    const outside: Rule.RuleModule = {
      ...upstream,
      create: (context) => ({
        Program: () => {
          context.report({
            loc: { line: 99, column: 0 },
            message:
              'React Hook "useX" is called conditionally. React Hooks must be called in the exact same order in every component render.',
          });
        },
      }),
    };
    expect(findings(outside, 'export {};', SOURCE)).toHaveLength(1);
  });

  it.each(exempt)('reports %s without the filter', (_name, filename, code) => {
    const afterFilter = findings(upstream, code, filename);
    expect(unfiltered(upstream, code, filename)).not.toStrictEqual(afterFilter);
  });
});
