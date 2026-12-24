import { afterEach, describe, expect, it, vi } from 'vitest';
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { analyzeCallbackProtocols, analyzeProductionCallbacks } from './analyze.mts';

const contracts = [
  {
    callee: 'WorkLoop',
    optionsArgument: 0,
    sourceCallbacks: ['produce'],
    correlatedCallbacks: [{ name: 'settled', inputIndex: 1 }],
    externalPublicationCallbacks: ['externalCommit'],
    snapshotReadMethods: ['snapshot'],
  },
];
function rules(source: string): string[] {
  return analyzeCallbackProtocols(source, { contracts }).map((finding) => finding.rule);
}

describe('callback protocol architecture rules', () => {
  it.each([
    [
      'applies configured callback roles independently of API or consumer names',
      `class Arbitrary {
      store = new WorkLoop({
        produce: () => this.read(),
        settled: (result) => consume(result),
        externalCommit: () => publish()
      });
      read() { return this.store.snapshot(); }
    }`,
      [
        'source-loader-does-not-merge-published-state',
        'correlated-callback-declares-correlation-input',
        'publication-owner-does-not-commit-external-state',
      ],
    ],
    [
      'follows method references, callback aliases, bound methods, and option spreads',
      `class Arbitrary {
      produce = this.first.bind(this);
      settings = {produce: this.produce, settled: this.finish};
      store = new WorkLoop({...this.settings});
      first() { return this.second(); }
      second() { const alias = this.store; return alias.snapshot(); }
      finish(outcome) { consume(outcome); }
    }`,
      [
        'source-loader-does-not-merge-published-state',
        'correlated-callback-declares-correlation-input',
      ],
    ],
    [
      'follows local callback references and target parameters through function calls',
      `function transform(target) { return target.snapshot(); }
      const produce = () => transform(result);
      const result = new WorkLoop({produce});
    `,
      ['source-loader-does-not-merge-published-state'],
    ],
    [
      'recognizes imported API aliases and computed snapshot access',
      `import {WorkLoop as Renamed} from 'library';
      class Arbitrary {
        store = new Renamed({produce: () => this['store']['snapshot']()});
      }
    `,
      ['source-loader-does-not-merge-published-state'],
    ],
    [
      'does not infer callback roles from method names or reject accepted metadata reads',
      `class Arbitrary {
      store = new WorkLoop({
        produce: () => this.source.snapshot(this.store.get('accepted-etag')),
        settled: (result, correlation) => this.accept(result, correlation)
      });
      loadAnything() { return this.store.snapshot(); }
      accept(result, correlation) { use(result, correlation); }
    }`,
      [],
    ],
    [
      'does not confuse another instance or a shadowed local variable with the target',
      `const other = externalSource;
      const produce = () => { const result = other; return result.snapshot(); };
      const result = new WorkLoop({produce});
    `,
      [],
    ],
    [
      'terminates recursive helper inspection and reports the reachable read once',
      `class Arbitrary {
      store = new WorkLoop({produce: () => this.recursive()});
      recursive() { this.recursive(); return this.store.snapshot(); }
    }`,
      ['source-loader-does-not-merge-published-state'],
    ],
    [
      'reports through parentheses, type assertions and satisfies wrappers around the read',
      `const produce = () => ((result! as Store) satisfies Store).snapshot();
      const result = new WorkLoop({produce: (produce)});
    `,
      ['source-loader-does-not-merge-published-state'],
    ],
    [
      'follows string and computed string option names but not numeric or dynamic ones',
      `new WorkLoop({'externalCommit': go, ['externalCommit']: go, [externalCommit]: go, 1: go});`,
      [
        'publication-owner-does-not-commit-external-state',
        'publication-owner-does-not-commit-external-state',
      ],
    ],
    [
      'inspects method shorthand callbacks inside a self-spreading option object',
      `const options = {...options, ...unknown, get extra() { return 1; }, settled(value) {}};
      new WorkLoop(options);`,
      ['correlated-callback-declares-correlation-input'],
    ],
    [
      'leaves an unmatched helper parameter unbound when a call passes too few arguments',
      `const read = (first, second) => first.snapshot();
      const result = new WorkLoop({produce: () => read(result)});`,
      ['source-loader-does-not-merge-published-state'],
    ],
    [
      'gives up on default, namespace, side effect and missing imports as callbacks',
      `import produce from 'a';
      import * as space from 'b';
      import 'c';
      const result = new WorkLoop({produce, settled: space, externalCommit: missing});`,
      ['publication-owner-does-not-commit-external-state'],
    ],
    [
      'matches the contract by the local name of a default import',
      `import WorkLoop from 'library';
      new WorkLoop({externalCommit: go});`,
      ['publication-owner-does-not-commit-external-state'],
    ],
    [
      'gives up on values that are neither initialised variables nor functions',
      `class Held {}
      let empty;
      function make(input) {
        return new WorkLoop({produce: input, settled: empty, externalCommit: Held});
      }`,
      ['publication-owner-does-not-commit-external-state'],
    ],
    [
      'gives up on missing and uninitialised class members',
      `class Arbitrary {
        later;
        store = new WorkLoop({produce: this.later, settled: this.missing});
      }`,
      [],
    ],
    [
      'terminates on circular aliases and self binding callbacks',
      `const first = second; const second = first;
      const bound = bound.bind(this);
      const result = new WorkLoop({produce: first, settled: bound});`,
      [],
    ],
    [
      'terminates on a self referencing access path',
      `const loop = loop.next;
      const result = new WorkLoop({produce: () => loop.snapshot()});`,
      [],
    ],
    [
      'cannot name the source of a read on a call result',
      `const result = new WorkLoop({produce: () => load().snapshot()});`,
      [],
    ],
    [
      'targets the left side of an assignment',
      `class Arbitrary {
        start() { this.store = new WorkLoop({produce: () => this.store.snapshot()}); }
      }`,
      ['source-loader-does-not-merge-published-state'],
    ],
    [
      'has no target for a fallback expression or a bare construction',
      `const produce = () => result.snapshot();
      const result = other || new WorkLoop({produce});
      new WorkLoop({produce});`,
      [],
    ],
    [
      'does not look inside functions the source callback only declares',
      `const result = new WorkLoop({produce: () => { const later = () => result.snapshot(); }});`,
      [],
    ],
    [
      'reports a helper read once when the helper is called twice',
      `const read = () => result.snapshot();
      const result = new WorkLoop({produce: () => { read(); read(); }});`,
      ['source-loader-does-not-merge-published-state'],
    ],
    [
      'ignores a source callback declared without a body',
      `declare function produce(): string;
      const result = new WorkLoop({produce});`,
      [],
    ],
    [
      'follows a callback passed into a helper and an import without an alias',
      `import {WorkLoop} from 'library';
      const run = (callback) => callback();
      const result = new WorkLoop({produce: () => run(() => result.snapshot())});`,
      ['source-loader-does-not-merge-published-state'],
    ],
    [
      'accepts constructions without options',
      `const first = new WorkLoop; const second = new WorkLoop();`,
      [],
    ],
  ])('%s', (_name, source, expected) => {
    expect(rules(source)).toEqual(expected);
  });

  it('scans nothing when the source root does not exist', () => {
    const missing = path.join(tmpdir(), 'callback-protocols-missing', 'src');

    expect(analyzeProductionCallbacks({ sourceRoot: missing, contracts })).toEqual({
      filesScanned: 0,
      findings: [],
    });
  });

  it('scans every production source under the root without a consumer allowlist', () => {
    const root = mkdtempSync(path.join(tmpdir(), 'callback-protocols-'));
    try {
      mkdirSync(path.join(root, 'arbitrary', 'nested'), { recursive: true });
      mkdirSync(path.join(root, '__tests__'));
      mkdirSync(path.join(root, 'node_modules'));
      mkdirSync(path.join(root, 'build'));
      const broken = `const c = new WorkLoop({produce: () => c.snapshot()});`;
      for (const file of [
        'one.ts',
        'arbitrary/nested/two.ts',
        '__tests__/skip.ts',
        'node_modules/skip.ts',
        'ignored.test.ts',
      ])
        writeFileSync(path.join(root, file), broken);
      writeFileSync(path.join(root, 'build/kept.ts'), broken);
      const result = analyzeProductionCallbacks({ sourceRoot: root, contracts });
      expect(result.filesScanned).toBe(3);
      expect(result.findings).toHaveLength(3);
      expect(result.findings.every((finding) => finding.line === 1 && finding.column > 0)).toBe(
        true,
      );
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
});

describe('callback protocol report command', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  async function runReport(sourceRoot: string | undefined, callee: readonly string[]) {
    vi.resetModules();
    vi.stubEnv('CALLBACK_PROTOCOL_SOURCE_ROOT', sourceRoot);
    const module = await import('./contracts.mts');
    module.callbackProtocolContracts.push(
      ...contracts.filter((item) => callee.includes(item.callee)),
    );
    const write = vi.spyOn(process.stdout, 'write').mockReturnValue(true);
    await import('./report.mts');
    const printed = write.mock.calls.map(([text]) => String(text)).join('');
    const exitCode = process.exitCode;
    process.exitCode = undefined;
    write.mockRestore();
    const parsed: unknown = JSON.parse(printed);
    return { printed: parsed, exitCode };
  }

  it('prints the findings under the selected source root and fails', async () => {
    const root = mkdtempSync(path.join(tmpdir(), 'callback-report-'));
    const file = path.join(root, 'one.ts');
    writeFileSync(file, 'new WorkLoop({externalCommit: go});');

    const result = await runReport(root, ['WorkLoop']);
    rmSync(root, { recursive: true, force: true });

    expect(result).toEqual({
      exitCode: 1,
      printed: {
        filesScanned: 1,
        findings: [
          {
            rule: 'publication-owner-does-not-commit-external-state',
            file,
            line: 1,
            column: 15,
            callee: 'WorkLoop',
          },
        ],
      },
    });
  });

  it('scans the project source root by default and succeeds without findings', async () => {
    const result = await runReport(undefined, []);

    expect(result).toEqual({ exitCode: undefined, printed: { filesScanned: 0, findings: [] } });
  });
});
