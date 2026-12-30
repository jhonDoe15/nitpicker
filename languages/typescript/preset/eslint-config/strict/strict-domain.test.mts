import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { ESLint, Linter } from 'eslint';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { tseslint } from '../registry/policy-plugins.mts';
import { nitpickerRules } from '../../eslint-plugin/index.mts';
import { functionalPlugin } from '../../eslint-plugin/type-identity/functional-plugin.mts';
import { linterConfigs } from '../typed/config-types.mts';
import { lintFixture } from '../../failure-messages/test-support/harness.mts';
import { strictDomainPolicy } from '../test-support/strict-scopes.mts';
import { typedDomainPolicy } from '../test-support/typed-domain-rules.mts';
import {
  lintTextOnEngine,
  verifyOnEngine,
} from '../../eslint-plugin/test-support/engine-cases/asked/asked-lint.mts';

const strictDomainConfig = await strictDomainPolicy();
const typedDomainRules = await typedDomainPolicy();

function messagesFor(filename: string, code: string) {
  return lintFixture({ config: strictDomainConfig, filename, code })
    .filter((m) => m.ruleId !== null)
    .map((m) => m.message);
}

const domainFile = 'src/main/features/billing/domain/invoice.ts';

describe('strict domain rules', () => {
  it('accept the allowed transforms and readonly data', () => {
    const code = `
type Line = { readonly price: number };
export function total(lines: readonly Line[]) {
  const prices = lines.map((line) => line.price).filter((price) => price > 0);
  const byPrice = Object.groupBy(prices, (price) => String(price));
  return Object.fromEntries(Object.entries(byPrice).flatMap(([key]) => [[key, 1]]));
}
`;
    expect(messagesFor(domainFile, code)).toEqual([]);
  });

  it('reports a mutation once, with the domain message', () => {
    expect(
      [
        ...new Set(
          messagesFor(domainFile, 'export function run(xs: number[]) { return xs.push(1); }'),
        ),
      ].sort(),
    ).toEqual([
      'domain/ code does not mutate arrays: build a new array with map, filter, flatMap or spread (toSorted, toReversed and toSpliced instead of sort, reverse and splice).',
      'domain/ types are readonly: write readonly T[] (or a readonly tuple) instead of a mutable array type.',
    ]);
    const assign = (target: string) =>
      `export function run(o: { readonly a: number }) { return Object.assign(${target}, o); }`;
    expect(messagesFor(domainFile, assign('o'))).toEqual([
      'domain/ code does not mutate objects: return a new object with spread, e.g. { ...value, field } (Object.assign is fine only onto a fresh object literal).',
    ]);
    expect(messagesFor(domainFile, assign('{}'))).toEqual([]);
  });

  it('reports a type predicate over unknown once, as an unknown parameter', () => {
    const code =
      "export function isRecord(value: unknown): value is Record<string, string> { return typeof value === 'object'; }";
    const ruleIds = lintFixture({ config: strictDomainConfig, filename: domainFile, code }).map(
      (m) => m.ruleId,
    );
    expect(ruleIds).toEqual(['nitpicker/no-unknown-in-domain']);
  });

  it('keeps react and other UI frameworks out of domain/', () => {
    const messageFor = (source: string) =>
      `domain/ does not import a UI framework or UI state library (\`${source}\`): components, hooks and stores live in adapters/ (or shared/ui) and call the logic in domain/, which takes and returns plain values. ` +
      'An exception fits only when a framework requires this file in domain/.';
    const banned: [string, string][] = [
      ['react', "import { useState } from 'react'; export const y = useState;"],
      [
        'react-dom/client',
        "import { createRoot } from 'react-dom/client'; export const y = createRoot;",
      ],
      ['react-native', "import { View } from 'react-native'; export const y = View;"],
      ['preact/hooks', "import { useState } from 'preact/hooks'; export const y = useState;"],
      ['react', "import type { ReactNode } from 'react'; export type A = ReactNode;"],
      ['react', "export function load() { return import('react'); }"],
      ['react', "export { useState } from 'react';"],
      ['react', "export * from 'react';"],
      ['react', "const react = require('react'); export const y = react;"],
      ['react', "import React = require('react'); export const y = React;"],
      [
        '@tanstack/react-query',
        "import { useQuery } from '@tanstack/react-query'; export const y = useQuery;",
      ],
      ['zustand', "import { create } from 'zustand'; export const y = create;"],
      [
        'next/navigation',
        "import { useRouter } from 'next/navigation'; export const y = useRouter;",
      ],
      ['expo-router', "import { Link } from 'expo-router'; export const y = Link;"],
      ['jotai', "import { atom } from 'jotai'; export const y = atom;"],
      ...[
        '@reduxjs/toolkit',
        'redux',
        'lucide-react',
        '@tabler/icons-react',
        'motion/react',
        'framer-motion',
        '@mui/material',
        'styled-components',
        '@emotion/styled',
        '@preact/signals-react',
      ].map((source): [string, string] => [
        source,
        `import { x } from '${source}'; export const y = x;`,
      ]),
    ];
    const reported = banned.map(([, code]) =>
      messagesFor(domainFile, code).filter((message) => message.startsWith('domain/')),
    );
    expect(reported).toEqual(banned.map(([source]) => [messageFor(source)]));
    const allowed = ['reactive-x', 'nextra-utils', '@acme/reactor', 'zod', 'motion-utils'];
    expect(
      allowed.map((source) =>
        messagesFor(domainFile, `import { x } from '${source}'; export const y = x;`),
      ),
    ).toEqual(allowed.map(() => []));
    expect(messagesFor('src/main/features/billing/adapters/view.ts', "import 'react';")).toEqual(
      [],
    );
  });

  it('keeps JSX out of domain/, also with the automatic runtime and no import', () => {
    const jsx = verifyOnEngine(new Linter({ cwd: typed.root }), {
      code: 'export const Badge = () => <span><b>{1}</b></span>;\nexport const List = () => <>{[]}</>;',
      config: linterConfigs([
        {
          files: ['**/*.tsx'],
          languageOptions: {
            parser: tseslint.parser,
            parserOptions: { ecmaFeatures: { jsx: true } },
          },
          plugins: { nitpicker: nitpickerRules },
          rules: { 'nitpicker/no-ui-framework-in-domain': 'error' },
        },
      ]),
      filename: path.join(typed.root, 'src/main/features/billing/domain/badge.tsx'),
    });

    expect(jsx.map(({ line, message }) => `${String(line)} ${message.slice(0, 24)}`)).toEqual([
      '1 domain/ does not render:',
      '2 domain/ does not render:',
    ]);
  });

  it('follows imports through shared/ to a UI framework', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-domain-shared-'));
    const files = {
      'tsconfig.json': '{}',
      'src/main/shared/ui/hooks.ts': "export { useState as useLocalState } from 'react';\n",
      'src/main/shared/ui/index.ts': "export * from './hooks';\n",
      'src/main/shared/money.ts': 'export const cents = (n: number) => n * 100;\n',
    };
    for (const [file, text] of Object.entries(files)) {
      mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
      writeFileSync(path.join(root, file), text);
    }
    const linted = (code: string) =>
      verifyOnEngine(new Linter({ cwd: root }), {
        code,
        config: linterConfigs(
          strictDomainConfig.map((entry) => ({ ...entry, files: ['**/*.ts'] })),
        ),
        filename: path.join(root, domainFile),
      })
        .filter(({ ruleId }) => ruleId === 'nitpicker/no-ui-framework-in-domain')
        .map(({ message }) => message.split(':')[0]);

    try {
      expect(linted("import { useLocalState } from '../../../shared/ui';")).toEqual([
        'domain/ does not import a UI framework or UI state library, here `react` through `../../../shared/ui`',
      ]);
      expect(linted("import { cents } from '../../../shared/money';")).toEqual([]);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it('reports the clock and I/O reached through the global object or a renamed date library', () => {
    const cases = [
      'export const now = () => globalThis.Date.now();',
      'export const now = () => window.Date.now();',
      'export const label = () => Date();',
      'export const today = () => new globalThis.Date();',
      'export const roll = () => self.Math.random();',
      'export const load = (url: string) => globalThis.fetch(url);',
      "export const load = (url: string) => globalThis['fetch'](url);",
      "export const env = () => globalThis.process.env['A'];",
      "import d from 'dayjs'; export const today = () => d();",
      "import * as m from 'moment'; export const today = () => m();",
    ];
    expect(cases.filter((code) => messagesFor(domainFile, code).length === 0)).toEqual([]);
    expect(
      messagesFor(
        domainFile,
        "import dayjs from 'dayjs'; export function parse(s: string) { return dayjs(s); }",
      ),
    ).toEqual([]);
    expect(
      messagesFor(
        domainFile,
        'export function at(ms: number) { return new Date(ms).getUTCHours(); }',
      ),
    ).toEqual([]);
  });

  it('does not apply outside domain/', () => {
    const code = 'let n = 1; for (const x of [1]) { n += x; } class A {}';
    expect(messagesFor('src/main/features/billing/adapters/db.ts', code)).toEqual([]);
    expect(messagesFor('src/main/shared/util.ts', code)).toEqual([]);
  });

  it('applies to nested domain files of every feature', () => {
    expect(messagesFor('src/main/features/other/domain/deep/x.ts', 'let n = 1;')).toHaveLength(1);
  });

  it('bans UI frameworks under a rule id of their own', () => {
    const ruleIds = lintFixture({
      config: strictDomainConfig,
      filename: domainFile,
      code: "import { useState } from 'react'; export const y = useState;",
    }).map(({ ruleId }) => ruleId);

    expect(ruleIds).toEqual(['nitpicker/no-ui-framework-in-domain']);
  });
});

const typed: { root: string; eslint: ESLint | undefined } = { root: '', eslint: undefined };

beforeAll(() => {
  typed.root = mkdtempSync(path.join(tmpdir(), 'nitpicker-domain-typed-'));
  writeFileSync(
    path.join(typed.root, 'tsconfig.json'),
    JSON.stringify({
      compilerOptions: { strict: true, lib: ['ES2022', 'DOM'], types: [] },
      include: ['*.ts'],
    }),
  );
  typed.eslint = new ESLint({
    cwd: typed.root,
    overrideConfigFile: true,
    overrideConfig: linterConfigs([
      ...strictDomainConfig.map((entry) => ({ ...entry, files: ['**/*.ts'] })),
      {
        files: ['**/*.ts'],
        languageOptions: {
          parser: tseslint.parser,
          parserOptions: {
            projectService: true,
            tsconfigRootDir: typed.root,
          },
        },
        plugins: { functional: functionalPlugin, nitpicker: nitpickerRules },
        rules: typedDomainRules,
      },
    ]),
  });
});

afterAll(() => {
  rmSync(typed.root, { recursive: true, force: true });
});

describe('unknown through an imported alias', () => {
  it('follows a type alias imported from another file', async () => {
    writeFileSync(
      path.join(typed.root, 'json.ts'),
      'export type JsonObject = Readonly<Record<string, unknown>>;\nexport type Name = string;\n',
    );
    const code = [
      "import type { JsonObject, Name } from './json.js';",
      'export type Event = { readonly payload: JsonObject; readonly name: Name };',
    ].join('\n');

    expect(
      (await typedFindings(code))
        .filter(({ ruleId }) => ruleId === 'nitpicker/no-unknown-in-domain')
        .map(lineAndRule),
    ).toEqual(['2 nitpicker/no-unknown-in-domain']);
  });
});

async function typedFindings(code: string) {
  const filePath = path.join(typed.root, 'invoice.ts');
  if (typed.eslint === undefined) {
    return [];
  }
  writeFileSync(filePath, code);
  const messages = await lintTextOnEngine(typed.eslint, {
    cwd: typed.root,
    code,
    filename: filePath,
  });
  return messages.map(({ line, ruleId, message }) => ({ line, ruleId, message }));
}

const lineAndRule = ({ line, ruleId }: { line: number; ruleId: string | null }) =>
  `${String(line)} ${String(ruleId)}`;

describe('readonly types and mutation of domain values', () => {
  it('checks parameters, return types and module values, not locals inside functions', async () => {
    const code = [
      'export const ids = [1, 2, 3];',
      'export function evens(xs: number[]): number[] {',
      '  const kept = xs.filter((x) => x % 2 === 0);',
      '  const seen = new Set(kept);',
      '  return [...seen];',
      '}',
      'export function copy(xs: readonly number[]) {',
      '  const out = [...xs];',
      '  return out;',
      '}',
    ].join('\n');

    const immutability = (await typedFindings(code))
      .filter(({ ruleId }) => ruleId === 'functional/prefer-immutable-types')
      .map(({ line, message }) => `${String(line)} ${message.split(' ')[0] ?? ''}`);

    expect(immutability).toEqual(['1 Variable', '2 Parameter', '2 Return', '7 Return']);
  });

  it('reports each way a local could still be mutated, once', async () => {
    const code = [
      'export function run<T extends Set<number>>(ms: number, n: number, rd: Readonly<Date>, make: () => T): number {',
      '  const d = new Date(ms); d.setUTCHours(0); rd.setTime(1);',
      '  const s = new Set<number>(); s.add(n); s.clear(); make().add(1);',
      "  const m = new Map<number, number>(); m.set(1, n); m['delete'](1);",
      '  const t = new Uint8Array(4); t.set([1, 2]); t.sort();',
      "  const a = [n]; a['push'](2); const k = 'pop'; a[k]();",
      '  Array.prototype.push.call(a, 3); a.push.bind(a)(4); const p = a.push;',
      '  const o = { x: n }; ({ x: o.x } = { x: 2 });',
      "  Reflect.set(o, 'x', 2); Reflect.apply(p, a, [5]);",
      '  [1, 2].map(s.add, s); Set.prototype.add.call(s, 2);',
      "  const q = new URLSearchParams(); q.append('a', 'b');",
      '  return d.getTime() + s.size + m.size + t.length + a.length + o.x + q.size;',
      '}',
    ].join('\n');

    const findings = await typedFindings(code);

    expect(
      findings
        .filter(({ ruleId }) => ruleId !== 'functional/prefer-immutable-types')
        .map(lineAndRule),
    ).toEqual([
      '1 no-restricted-syntax',
      '2 nitpicker/no-mutating-method-in-domain',
      '2 nitpicker/no-mutating-method-in-domain',
      '3 nitpicker/no-mutating-method-in-domain',
      '3 nitpicker/no-mutating-method-in-domain',
      '3 nitpicker/no-mutating-method-in-domain',
      '4 nitpicker/no-mutating-method-in-domain',
      '4 nitpicker/no-mutating-method-in-domain',
      '5 nitpicker/no-mutating-method-in-domain',
      '5 no-restricted-syntax',
      '6 nitpicker/no-mutating-method-in-domain',
      '6 nitpicker/no-mutating-method-in-domain',
      '7 no-restricted-syntax',
      '7 no-restricted-syntax',
      '7 nitpicker/no-mutating-method-in-domain',
      '8 no-restricted-syntax',
      '9 no-restricted-syntax',
      '9 no-restricted-syntax',
      '10 nitpicker/no-mutating-method-in-domain',
      '10 nitpicker/no-mutating-method-in-domain',
      '11 nitpicker/no-mutating-method-in-domain',
    ]);
    expect(findings.find(({ line }) => line === 11)?.message).toBe(
      'domain/ code does not mutate values, and URLSearchParams.append changes the value it is called on: build a new value instead, e.g. new Set([...set, x]), new Map([...map, [key, value]]), new Map(xs.map((x) => [x.id, x] as const)) or new Date(ms + delta).',
    );
  });

  it('accepts reads, fresh values and objects whose methods only share a name', async () => {
    const code = [
      'type Money = { readonly add: (a: number, b: number) => number };',
      'export function shift(ms: number, xs: readonly number[], money: Money): number {',
      '  const seen = new Set(xs);',
      '  const next = new Set([...seen, 1]);',
      '  const byId = new Map(xs.map((x) => [x, x] as const));',
      '  const day = new Date(ms).getUTCDate();',
      "  const params = { sort: 'asc' };",
      '  const total = money.add(next.size, byId.size);',
      '  return total + day + (seen.has(1) ? 1 : 0) + params.sort.length;',
      '}',
    ].join('\n');

    expect(await typedFindings(code)).toEqual([]);
  });
});
