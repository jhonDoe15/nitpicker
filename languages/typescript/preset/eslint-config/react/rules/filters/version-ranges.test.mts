import { afterAll, describe, expect, it } from 'vitest';
import { reactMajorFrom } from '../../../../dependency-versions/upgrade-note.mts';
import { carriesUpgradeNote } from '../../../../dependency-versions/upgrade-note.mts';
import { reactProject, reactProjectReports, removeReactProject } from './react-project-lint.mts';

const roots = [17, 18, 19].map((major) => ({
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

const forwardedInput = [
  "import { forwardRef } from 'react';",
  'export const Input = forwardRef<HTMLInputElement>((props, ref) => <input ref={ref} {...props} />);',
].join('\n');

async function gatedReports(major: number, code: string) {
  const root = roots.find((project) => project.major === major)?.root ?? '';
  const reports = await reactProjectReports(root, { major });
  return (await reports(code))
    .filter(({ rule }) => rule in reactMajorFrom)
    .map(({ rule, message }) => [rule, carriesUpgradeNote(rule, message)]);
}

describe('rules that apply from a React version', () => {
  it.each([
    [17, [['react-x/refs', true]]],
    [18, [['react-x/refs', false]]],
  ])('on React %i reports the latest-callback ref write as %j', async (major, expected) => {
    expect(await gatedReports(major, latestCallback)).toEqual(expected);
  });

  it.each([
    [18, [['react-x/no-forward-ref', true]]],
    [19, [['react-x/no-forward-ref', false]]],
  ])('on React %i reports forwardRef as %j', async (major, expected) => {
    expect(await gatedReports(major, forwardedInput)).toEqual(expected);
  });

  it('names the React major to upgrade to in the report', async () => {
    const reports = await reactProjectReports(roots[1]?.root ?? '', { major: 18 });
    const messages = (await reports(forwardedInput))
      .filter(({ rule }) => rule === 'react-x/no-forward-ref')
      .map(({ message }) => message);

    expect(messages).toHaveLength(1);
    expect(messages[0]).toMatch(/ Applies when you upgrade react to 19 or later\.$/u);
  });
});
