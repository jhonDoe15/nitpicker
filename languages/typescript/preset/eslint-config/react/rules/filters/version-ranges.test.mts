import { afterAll, describe, expect, it } from 'vitest';
import { appliesToReact, reactMajorFrom } from '../third-party-rules.mts';
import { reactProject, reactProjectLint, removeReactProject } from './react-project-lint.mts';

const roots = [17, 18].map((major) => ({
  major,
  root: reactProject({ react: `${String(major)}.0.0`, 'react-dom': `${String(major)}.0.0` }),
}));

afterAll(() => {
  for (const { root } of roots) {
    removeReactProject(root);
  }
});

const latestCallback = [
  "import { useRef } from 'react';",
  'type Props = { onRowClick: (id: string) => void };',
  'export function Table({ onRowClick }: Props) {',
  '  const latest = useRef(onRowClick);',
  '  latest.current = onRowClick;',
  "  return <button type='button' onClick={() => { latest.current('a'); }}>row</button>;",
  '}',
].join('\n');

describe('rules that apply from a React version', () => {
  it.each([
    [17, []],
    [18, ['react-x/refs']],
  ])('on React %i reports the latest-callback ref write as %j', async (major, expected) => {
    const root = roots.find((project) => project.major === major)?.root ?? '';
    const lint = await reactProjectLint(root, { major });

    expect((await lint(latestCallback)).filter((id) => id.startsWith('react-x/'))).toEqual(
      expected,
    );
  });

  it('applies every gated rule from its major, and every rule when the version is unknown', () => {
    const applied = Object.entries(reactMajorFrom).map(([id, from]) => [
      id,
      [from - 1, from, undefined].map((major) => appliesToReact(id, major)),
    ]);

    expect(applied).toEqual([
      ['react-x/refs', [false, true, true]],
      ['react-x/no-forward-ref', [false, true, true]],
      ['react-x/no-context-provider', [false, true, true]],
    ]);
    expect(appliesToReact('react-x/no-missing-key', 16)).toBe(true);
  });
});
