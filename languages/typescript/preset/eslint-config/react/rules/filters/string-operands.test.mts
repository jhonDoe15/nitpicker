import type { Rule } from 'eslint';
import { afterAll, describe, expect, it } from 'vitest';
import { REACT_PLATFORM_SETTING } from '../third-party-rules.mts';
import { stringsByPlatform } from './string-operands.mts';
import {
  reactProject,
  reactProjectLint,
  removeReactProject,
} from './test-support/react-project-lint.mts';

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
      'a string or a branded string',
      "type Id = string & { readonly brand: 'id' }; export function Panel({ id }: { id: string | Id }) { return <div>{id && <b>{id}</b>}</div>; }",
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

function isContext(value: object): value is Rule.RuleContext {
  return 'settings' in value && 'report' in value;
}

function contextOf(settings: Rule.RuleContext['settings']): Rule.RuleContext {
  const context = { settings, report: () => undefined };
  if (!isContext(context)) {
    throw new Error('The context lost its shape.');
  }
  return context;
}

describe('stringsByPlatform settings', () => {
  function settingsSeen(settings: Rule.RuleContext['settings']): unknown[] {
    const seen: unknown[] = [];
    const rule: Rule.RuleModule = {
      create: (context) => {
        seen.push(context.settings['react-x']);
        return {};
      },
    };
    const wrapped = stringsByPlatform(rule);
    const context = contextOf(settings);
    wrapped.create(context);
    wrapped.create(context);
    return seen;
  }

  it('adds the string version for native when the project has no react settings', () => {
    const seen = settingsSeen({ [REACT_PLATFORM_SETTING]: 'native' });

    expect(seen).toEqual([{ version: '17.0.0' }, { version: '17.0.0' }]);
    expect(seen[0]).toBe(seen[1]);
  });

  it('leaves the settings alone for a platform that is neither web nor native', () => {
    expect(settingsSeen({ [REACT_PLATFORM_SETTING]: 'other', 'react-x': { a: 1 } })).toEqual([
      { a: 1 },
      { a: 1 },
    ]);
  });
});
