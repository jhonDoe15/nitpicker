import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { buildFlags, vet, VET_REPORT } from './go-vet.mts';
import { vetFindings } from '../typed/go-report-readers.mts';
import { createGoContext } from '../go-steps.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-go-vet-'));
mkdirSync(path.join(root, 'shop'));
writeFileSync(
  path.join(root, 'shop/price.go'),
  'package shop\n\nimport "fmt"\n\nfunc Show(n int) string {\n\treturn fmt.Sprintf("%s", n)\n}\n\nfunc Again(n int) string {\n\treturn fmt.Sprintf("%s", n)\n}\n',
);

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const diagnostic = (line: number) => `{
\t"example.com/shop": {
\t\t"printf": [
\t\t\t{
\t\t\t\t"posn": "${root}/shop/price.go:${String(line)}:9",
\t\t\t\t"message": "fmt.Sprintf format %s has arg n of wrong type int"
\t\t\t}
\t\t]
\t}
}`;

describe('vetFindings', () => {
  it('reads analyzer diagnostics and compile errors, keyed by message and source line', () => {
    const text = [
      '# example.com/shop/broken',
      'vet: broken/b.go:4:9: undefined: missing',
      '# example.com/shop',
      diagnostic(6),
      '# [example.com/shop]',
      diagnostic(10),
      diagnostic(10),
    ].join('\n');
    const findings = vetFindings(root, text);
    expect(
      findings.map(({ tool, rule, path: file, location }) => [
        tool,
        rule,
        file,
        fieldOf(location, 'line'),
      ]),
    ).toEqual([
      ['build', 'compile-error', 'broken/b.go', 4],
      ['vet', 'printf', 'shop/price.go', 6],
      ['vet', 'printf', 'shop/price.go', 10],
    ]);
    const identities = findings.map(({ identity }) => identity.split(':'));
    expect(identities.map(([, ...occurrence]) => occurrence.join(':'))).toEqual([
      'occurrence:1',
      'occurrence:1',
      'occurrence:2',
    ]);
    expect(identities[1]?.[0]).toBe(identities[2]?.[0]);
    expect(findings[0]?.message).toBe(
      'undefined: missing. The code does not compile; fix it before anything else is checked.',
    );
  });

  it('ignores positions outside the project', () => {
    expect(vetFindings(root, 'vet: /elsewhere/x.go:1:1: broken')).toEqual([]);
  });

  it.each([
    ['stdout, as Go 1.26 writes it', { stdout: diagnostic(6), stderr: '' }],
    ['stderr, as older Go writes it', { stdout: '', stderr: diagnostic(6) }],
  ])('reads the JSON diagnostics from %s', (_stream, output) => {
    const reportRoot = mkdtempSync(path.join(root, 'report-'));
    vet(
      createGoContext({
        projectRoot: root,
        settings: {},
        policy: {},
        reportRoot,
        environment: {},
        spawn: () => ({ status: 0, ...output }),
      }),
    );
    const findings = vetFindings(root, readFileSync(path.join(reportRoot, VET_REPORT), 'utf8'));
    expect(findings.map(({ rule, path: file }) => `${rule} ${file}`)).toEqual([
      'printf shop/price.go',
    ]);
  });

  it('passes build tags to every go command', () => {
    expect(buildFlags({ buildTags: ['integration', 'linux'] })).toEqual([
      '-tags=integration,linux',
    ]);
    expect(buildFlags({})).toEqual([]);
  });
});

describe('go vet output it cannot place', () => {
  it('fails when vet fails without a diagnostic', () => {
    const context = createGoContext({
      projectRoot: root,
      reportRoot: root,
      environment: {},
      spawn: () => ({ status: 1, stderr: 'go: cannot find module' }),
    });
    expect(() => {
      vet(context);
    }).toThrow('go vet exited 1');
  });

  it.each([
    ['without a position', '{"p":{"printf":[{"message":"m"}]}}'],
    ['with a position that names no line', '{"p":{"printf":[{"posn":"x","message":"m"}]}}'],
  ])('leaves out a diagnostic %s', (_case, json) => {
    expect(vetFindings(root, json.replace('{', '{\n').replace(/\}$/u, '\n}'))).toEqual([]);
  });

  it('reads a compile error that names no column', () => {
    const [finding] = vetFindings(root, 'vet: shop/price.go:3: undefined: missing');
    expect(fieldOf(finding, 'location')).toEqual({ line: 3 });
  });
});
