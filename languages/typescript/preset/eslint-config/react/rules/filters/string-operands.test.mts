import { afterAll, describe, expect, it } from 'vitest';
import { reactProject, reactProjectLint, removeReactProject } from './react-project-lint.mts';

const RULE = 'react-x/no-leaked-conditional-rendering';
const web = reactProject({ react: '17.0.2', 'react-dom': '17.0.2' });
const native = reactProject({ react: '19.0.0', 'react-native': '0.80.0' });
const bare = reactProject({ react: '17.0.2' });
const lintWeb = await reactProjectLint(web, { major: 17 });
const lintNative = await reactProjectLint(native, { major: 19 });
const lintBare = await reactProjectLint(bare, { major: 17 });

afterAll(() => {
  for (const root of [web, native, bare]) {
    removeReactProject(root);
  }
});

const optionalString = [
  'type Result = { responseJson?: string | null };',
  'export function Panel({ result }: { result: Result }) {',
  '  return <div>{result.responseJson && <pre>{result.responseJson}</pre>}</div>;',
  '}',
].join('\n');

function leaks(findings: readonly string[]): number {
  return findings.filter((id) => id === RULE).length;
}

describe('react-x/no-leaked-conditional-rendering by platform', () => {
  it.each([
    ['an optional string', optionalString],
    [
      'an inferred string',
      "export function Panel({ id }: { id: number }) { const label = id > 0 ? 'x' : ''; return <div>{label && <b>{label}</b>}</div>; }",
    ],
    [
      'a string literal union or null',
      "export function Panel({ mode }: { mode: 'a' | 'b' | null }) { return <div>{mode && <b>{mode}</b>}</div>; }",
    ],
    [
      'a branded string',
      "type Id = string & { readonly brand: 'id' }; export function Panel({ id }: { id: Id | undefined }) { return <div>{id && <b>{id}</b>}</div>; }",
    ],
    [
      'a generic constrained to string',
      'export function Panel<T extends string>({ value }: { value: T }) { return <div>{value && <b>{value}</b>}</div>; }',
    ],
  ])('lets %s through in a react-dom project on React 17', async (_name, code) => {
    expect(leaks(await lintWeb(code))).toBe(0);
  });

  it.each([
    [
      'a number',
      'export function Panel({ items }: { items: string[] }) { return <div>{items.length && <b>list</b>}</div>; }',
    ],
    [
      'a string or number',
      'export function Panel({ value }: { value: string | number }) { return <div>{value && <b>x</b>}</div>; }',
    ],
    [
      'unknown',
      'export function Panel({ value }: { value: unknown }) { return <div>{value && <b>x</b>}</div>; }',
    ],
  ])('still reports %s in a react-dom project', async (_name, code) => {
    expect(leaks(await lintWeb(code))).toBe(1);
  });

  it('reports a string in a React Native app on React 19', async () => {
    expect(leaks(await lintNative(optionalString))).toBe(1);
  });

  it('keeps the plugin behaviour when neither react-dom nor react-native is a dependency', async () => {
    expect(leaks(await lintBare(optionalString))).toBe(1);
  });
});
