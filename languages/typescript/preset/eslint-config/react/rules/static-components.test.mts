import tseslint from 'typescript-eslint';
import { describe, expect, it } from 'vitest';
import { defaultResolvedLayout } from '../../../layout.mts';
import { lintFixture } from '../../../failure-messages/test-support/typed/lint-fixture.mts';
import { reactSyntaxConfigFor } from '../react-scope.mts';

const config = [
  { languageOptions: { parser: tseslint.parser } },
  ...(await reactSyntaxConfigFor(defaultResolvedLayout)),
];

function ruleIdsFor(body: string) {
  const code = `import { withTheme } from 'theme';\nexport function Panel() { ${body} }`;
  return lintFixture({ config, filename: 'src/main/ui/panel.tsx', code }).map(
    ({ ruleId }) => ruleId,
  );
}

describe('components created during render', () => {
  it.each([
    ['a function declaration', 'function Inner() { return <i />; } return <Inner />;'],
    ['an arrow function', 'const Inner = () => <i />; return <Inner />;'],
  ])('report %s once, as a nested definition', (_name, body) => {
    expect(ruleIdsFor(body)).toEqual(['react-x/no-nested-component-definitions']);
  });

  it('report a component built by a call once, at its use', () => {
    expect(ruleIdsFor('const Themed = withTheme(Card); return <Themed />;')).toEqual([
      'react-x/static-components',
    ]);
  });

  it.each([
    ['a hook result', 'const [Root, rootProps] = useSlot(Card); return <Root {...rootProps} />;'],
    [
      'a useMemo pick',
      'const open = useOpen(); const Tag = useMemo(() => (open ? Card : Row), [open]); return <Tag />;',
    ],
    [
      'a useMemo pick with a fallback',
      'const custom = useCustom(); const Tag = useMemo(() => custom ?? Card, [custom]); return <Tag />;',
    ],
    [
      'a useMemo pick behind a type assertion',
      'const open = useOpen(); const Tag = useMemo(() => (open ? Card : Row) as typeof Card, [open]); return <Tag />;',
    ],
  ])('leave a component from %s alone', (_name, body) => {
    expect(ruleIdsFor(body)).toEqual([]);
  });

  it.each([
    ['always', 'const Themed = useMemo(() => withTheme(Card), []); return <Themed />;'],
    [
      'in one branch',
      'const on = useOn(); const Themed = useMemo(() => { if (on) { return withTheme(Card); } return Card; }, [on]); return <Themed />;',
    ],
  ])('report a useMemo that builds a component %s', (_name, body) => {
    expect(ruleIdsFor(body)).toEqual(['react-x/static-components']);
  });

  it('leave a module-level component alone', () => {
    expect(ruleIdsFor('return <Card />;')).toEqual([]);
  });
});

describe('impure calls during render', () => {
  it('report a random key once, under the key rule', () => {
    expect(
      ruleIdsFor('return <ul>{[1].map((n) => <li key={Math.random()}>{n}</li>)}</ul>;'),
    ).toEqual(['nitpicker/react-no-random-key']);
  });

  it('still report an impure call outside a key', () => {
    expect(ruleIdsFor('return <p>{Math.random()}</p>;')).toEqual(['react-x/purity']);
  });
});
