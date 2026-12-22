import { describe, expect, it } from 'vitest';
import { sharedFactFindings } from '../../facts/evaluate.mts';

const SERVICE = 'src/main/java/shop/service/OrderService.java';
const STORE = 'src/main/java/shop/store/OrderStore.java';

function row(file: string, name: string, shallow: boolean) {
  return {
    package: name,
    file,
    line: 6,
    files: 2,
    interfaceMembers: 6,
    interface: 14,
    implementation: 7,
    bodies: 6,
    thinBodies: 6,
    passThroughs: 5,
    depth: 0.5,
    shallow,
  };
}

function run(depth: readonly object[], policy: object = {}, extra: readonly string[] = []) {
  return sharedFactFindings(
    {
      modules: [SERVICE, STORE, ...extra].map((file) => ({ file, role: 'production' })),
      types: [],
      callables: [],
      depth,
    },
    { language: 'java', analyzerName: 'java', policy, rules: ['shallow-module'] },
  );
}

describe('shallow-module', () => {
  it('reports the packages the engine marks shallow, report-only, on their widest file', () => {
    const findings = run([row(SERVICE, 'shop.service', true), row(STORE, 'shop.store', false)]);
    expect(
      findings.map(({ rule, path, identity, classification, location }) => ({
        rule,
        path,
        identity,
        classification,
        location,
      })),
    ).toEqual([
      {
        rule: 'shallow-module',
        path: SERVICE,
        identity: 'shallow-module:shop.service',
        classification: 'descriptive',
        location: { line: 6 },
      },
    ]);
    expect(findings[0]?.message).toBe(
      'Package `shop.service` is a shallow module: its exported interface has 6 members (a cost of 14, one per member plus one per parameter) and only 7 statements stand behind it (0.5 per unit of cost). 6 of its 6 method bodies are one statement or less, and 5 hand their parameters on unchanged, so callers learn an interface as large as the code it hides. Merge the layer into the one it forwards to, or move the work its callers do around these calls behind it. If this is intended, add {"rule":"shallow-module","paths":["src/main/java/shop/service/OrderService.java"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    );
  });

  it('names the default package and leaves its symbol out', () => {
    const [finding] = run([row(SERVICE, '', true)]);

    expect([
      finding?.identity,
      finding?.symbol,
      finding?.message.split(' is a shallow')[0],
    ]).toEqual(['shallow-module:', undefined, 'The default package']);
  });

  it('names a folder and counts function bodies for a TypeScript surface', () => {
    const file = 'src/index.ts';
    const [finding] = run([row(file, 'src/api/', true)], {}, [file]);

    expect([
      finding?.message.split(' is a shallow module')[0],
      finding?.message.match(/\d+ of its \d+ \w+ bodies/u)?.[0],
    ]).toEqual(['Folder `src/api`', '6 of its 6 function bodies']);
  });

  it('names a Rust module and counts method bodies', () => {
    const file = 'src/lib.rs';
    const [finding] = run([row(file, 'crate::api', true)], {}, [file]);

    expect([
      finding?.message.split(' is a shallow module')[0],
      finding?.message.match(/\d+ of its \d+ \w+ bodies/u)?.[0],
    ]).toEqual(['Module `crate::api`', '6 of its 6 method bodies']);
  });

  it('leaves out a package the project lists as an exception', () => {
    const policy = { exceptions: [{ rule: 'shallow-module', paths: [SERVICE], reason: 'facade' }] };
    expect(run([row(SERVICE, 'shop.service', true)], policy)).toEqual([]);
  });

  it('rejects a depth row whose file is not one of the modules', () => {
    expect(() => run([row('src/main/java/Other.java', 'other', true)])).toThrow(
      /facts\.depth\[0\]\.file is "src\/main\/java\/Other\.java", which is not in facts\.modules/u,
    );
  });
});
