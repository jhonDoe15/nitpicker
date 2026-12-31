import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { parseChangedLines } from '../../git/patches/changed-lines.mts';
import { compareFindings } from '../compare.mts';
import type { CompareRequest } from '../model/compare-types.mts';
import { compareInEngine } from './compare-in-engine.mts';

let seed = 1;
const rnd = (n: number) => (seed = (seed * 48271) % 2147483647) % n;
const pick = <T,>(list: T[]) => list[rnd(list.length)]!;
const maybe = (p: number) => rnd(100) < p;
const paths = [
  'src/a.ts',
  'src/b.ts',
  'lib/a.ts',
  'src/com/acme/Foo.java',
  'src/org/acme/Foo.java',
  'pkg/mod.py',
  'pkg/sub/mod.py',
  'src/x.kt',
  'lib/x.kt',
  'src/index.ts',
  'é/ü.ts',
  '.',
];
const route =
  ' If this is intended, add {"rule":"r","paths":["src/a.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.';
const words = [
  'com.acme.Foo',
  'org.acme.Foo',
  "'./b'",
  "'../lib/a'",
  'line 12',
  'Foo',
  'abcde',
  'qzxvk',
  'ab12c',
  '<id>',
  '<n>',
  '`x`',
  'value',
];
function finding(i: number) {
  const tool = pick(['eslint', 'java']);
  const rule = pick(['r1', 'r2', 'near-duplicate']);
  const identity = pick([
    `id${rnd(6)}`,
    `id${rnd(4)}#${rnd(4)}`,
    `x|occurrence:${rnd(4)}`,
    `pair:b|a${rnd(3)}`,
    `cycle:${pick(paths)}>${pick(paths)}>${pick(paths)}`,
    `package-edge:app->core`,
    `package:app:coupling`,
    `class:Foo#${rnd(3)}`,
    `com.acme.Foo#m(Lcom/acme/Foo;)`,
    `Lib(LFoo;)V`,
    `import:${pick(words)}`,
    `x@:src:a`,
    `src/a.ts|${rnd(3)}`,
    `near-duplicate:src/a.ts#f${rnd(3)}|src/b.ts#g${rnd(3)}`,
    `near-duplicate-run:src/a.ts#f${rnd(3)}|lib/a.ts#g${rnd(2)}`,
  ]);
  const line = 1 + rnd(14);
  return {
    tool,
    rule,
    path: pick(paths),
    identity,
    message: `${pick(words)} ${pick(words)} ${pick(words)}.${maybe(30) ? route : ''}`,
    classification: pick(['enforceable', 'enforceable', 'descriptive']),
    ...(maybe(30) ? { symbol: pick(['f', 'g', 'com.acme.Foo.m']) } : {}),
    ...(maybe(20) ? { metric: { name: 'm', value: rnd(5) } } : {}),
    ...(maybe(25)
      ? {
          ratchet: {
            key: `k${rnd(3)}`,
            value: rnd(8) + (maybe(20) ? 0.5 : 0),
            ...(maybe(30) ? { declarationKey: `d${rnd(3)}` } : {}),
            ...(maybe(40) ? { worseMessage: `worse than {base}.${maybe(50) ? route : ''}` } : {}),
            ...(maybe(40)
              ? {
                  growthAdvice: 'was {base}',
                  ...(maybe(50) ? { growthAllowedForm: 'form {base}' } : {}),
                }
              : {}),
            ...(maybe(20) ? { existingCodeOnly: true } : {}),
            ...(maybe(20) ? { pathIsFolder: true, folderFiles: rnd(4) } : {}),
            ...(maybe(20) ? { divisible: true } : {}),
            ...(maybe(20)
              ? {
                  mustKeepUnchangedLines: [
                    { path: pick(paths), startLine: line, endLine: line + rnd(3) },
                  ],
                }
              : {}),
          },
        }
      : {}),
    ...(maybe(25)
      ? {
          anchor: {
            key: `a${rnd(3)}`,
            ...(maybe(30) ? { requireUnchangedLine: true } : {}),
            ...(maybe(20) ? { otherKeys: [`a${rnd(3)}`] } : {}),
            ...(maybe(30) ? { moveKey: `m${rnd(2)}` } : {}),
          },
        }
      : {}),
    ...(maybe(10)
      ? {
          cause: { units: [{ unit: 'u', folders: ['src'] }], folders: [pick(['src', 'lib', '.'])] },
        }
      : {}),
    ...(maybe(30) ? { tokens: ['a', pick(words), pick(words), 'z'].slice(0, 2 + rnd(3)) } : {}),
    ...(maybe(80)
      ? {
          location: {
            line,
            ...(maybe(40) ? { endLine: line + rnd(3) } : {}),
            ...(maybe(40) ? { column: rnd(5) } : {}),
          },
        }
      : {}),
    ...(maybe(20) ? { allowedForm: pick(['worse', 'Foo']) } : {}),
    ...(maybe(4)
      ? {
          toolNotRun: true,
          ...(maybe(50) ? { notRunScope: ['src'] } : {}),
          ...(maybe(50) ? { notRunIdentityPrefix: 'id' } : {}),
        }
      : {}),
    extra: i,
  };
}
function touched() {
  if (maybe(20)) return undefined;
  const diff: string[] = [];
  const sources = new Map<string, { base: string; head: string }>();
  for (const file of paths.slice(0, 6)) {
    if (maybe(50)) continue;
    const at = 1 + rnd(8);
    diff.push(
      `diff --git a/${file} b/${file}`,
      `--- a/${file}`,
      `+++ b/${file}`,
      `@@ -${at},${1 + 0} +${at},2 @@`,
      `-old${rnd(3)}`,
      `+new${rnd(3)}`,
      `+x = ${rnd(3)}`,
    );
    if (maybe(70))
      sources.set(file, {
        base: Array.from({ length: 15 }, () => `x = ${rnd(2)}`).join('\n'),
        head: Array.from({ length: 16 }, () => `x = ${rnd(2)}`).join('\n'),
      });
  }
  return {
    changedLines: parseChangedLines(diff.join('\n'), '.', () => sources),
    isStrictRule: (rule: string) => rule !== 'r2',
    mustMeetOnEditedLines: (rule: string) => rule === 'r1',
  };
}
function requestFor(run: number): CompareRequest {
  seed = run * 7919 + 13;
  const all = Array.from({ length: 2 + rnd(24) }, (_, i) => finding(i));
  const base = all.filter(() => maybe(65));
  const head = [
    ...all
      .filter(() => maybe(65))
      .map((f) =>
        maybe(25)
          ? { ...f, identity: `${f.identity}x`, path: maybe(50) ? pick(paths) : f.path }
          : f,
      ),
    ...Array.from({ length: rnd(5) }, (_, i) => finding(100 + i)),
  ];
  const renames = new Map(
    maybe(60)
      ? ([
          ['src/a.ts', 'lib/a.ts'],
          ['src/com/acme/Foo.java', 'src/org/acme/Foo.java'],
          ['pkg/mod.py', 'pkg/sub/mod.py'],
          ['src/x.kt', 'lib/x.kt'],
          ['src/b.ts', 'lib/a.ts'],
        ].filter(() => maybe(50)) as [string, string][])
      : [],
  );
  const request = {
    baseFindings: base,
    headFindings: head,
    baseToHeadRenames: renames,
    baseToHeadDirectories: new Map(maybe(30) ? [['src', 'lib']] : []),
    baseToHeadPackages: new Map(maybe(30) ? [['app', 'web']] : []),
    touchedCode: touched(),
    unknownOnBase: maybe(30) ? (f: { rule: string }) => f.rule === 'r1' : undefined,
  };
  return request as unknown as CompareRequest;
}

function outcome(compare: (request: CompareRequest) => unknown, request: CompareRequest): string {
  try {
    return JSON.stringify(compare(request));
  } catch (error) {
    return `error ${(error as Error).message}`;
  }
}

const RUNS = 150;

describe.skipIf(findEngine(process.env) === undefined)('matching findings in the engine', () => {
  it('gives what the TypeScript matching gives on generated findings', () => {
    for (let run = 0; run < RUNS; run += 1) {
      const request = requestFor(run);
      expect(outcome(compareInEngine, request), `run ${String(run)}`).toBe(
        outcome(compareFindings, request),
      );
    }
  }, 120_000);
});
