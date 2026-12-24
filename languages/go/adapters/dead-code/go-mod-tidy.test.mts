import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { createGoContext } from '../go-steps.mts';
import { tidy } from './go-mod-tidy.mts';
import { tidyFindings } from '../typed/go-report-readers.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-go-tidy-'));
writeFileSync(
  path.join(root, 'go.mod'),
  [
    'module shop',
    '',
    'go 1.24',
    '',
    'require (',
    '\tgithub.com/old/thing v1.2.0',
    '\tgolang.org/x/sync v0.10.0 // indirect',
    '\tgolang.org/x/text v0.20.0 // indirect',
    '\tgithub.com/pinned/lib v1.0.0 // pinned for CVE-1',
    ')',
    '',
    'exclude (',
    '\tgithub.com/bad/release v0.9.0',
    ')',
    '',
  ].join('\n'),
);

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const DIFF = [
  'diff current/go.mod tidy/go.mod',
  '--- current/go.mod',
  '+++ tidy/go.mod',
  '@@ -1,9 +1,9 @@',
  ' module shop',
  ' ',
  '-go 1.24',
  '+go 1.25.0',
  ' ',
  ' require (',
  '-\tgithub.com/old/thing v1.2.0',
  '-\tgolang.org/x/sync v0.10.0 // indirect',
  '+\tgithub.com/new/client v0.3.1',
  '+\tgolang.org/x/sync v0.10.0',
  '+\tgolang.org/x/net v0.30.0 // indirect',
  ' \tgolang.org/x/text v0.20.0 // indirect',
  '-\tgithub.com/pinned/lib v1.0.0 // pinned for CVE-1',
  ' )',
  ' ',
  ' exclude (',
  '-\tgithub.com/bad/release v0.9.0',
  ' )',
  '',
  'diff current/go.sum tidy/go.sum',
  '--- current/go.sum',
  '+++ tidy/go.sum',
  '@@ -0,0 +1 @@',
  '+github.com/new/client v0.3.1 h1:abc=',
  '',
].join('\n');

describe('go mod tidy findings', () => {
  it('reports requirements tidy removes and direct ones it adds, not markers, excludes or go.sum', () => {
    expect(tidyFindings(root, DIFF)).toEqual([
      {
        tool: 'dependencies',
        rule: 'unused-dependency',
        path: 'go.mod',
        identity: 'unused-dependency:github.com/old/thing',
        message:
          'go.mod requires github.com/old/thing, but no package of the module needs it. Run `go mod tidy`.',
        classification: 'enforceable',
        location: { line: 6 },
      },
      {
        tool: 'dependencies',
        rule: 'unused-dependency',
        path: 'go.mod',
        identity: 'unused-dependency:github.com/pinned/lib',
        message:
          'go.mod requires github.com/pinned/lib, but no package of the module needs it. Run `go mod tidy`.',
        classification: 'enforceable',
        location: { line: 9 },
      },
      {
        tool: 'dependencies',
        rule: 'unlisted-dependency',
        path: 'go.mod',
        identity: 'unlisted-dependency:github.com/new/client',
        message:
          'The code imports a package of github.com/new/client, which go.mod does not require. Run `go mod tidy`.',
        classification: 'enforceable',
      },
    ]);
  });

  it('reports no unused requirement when go.mod cannot be read', () => {
    const missing = path.join(root, 'absent');
    expect(tidyFindings(missing, DIFF).map(({ rule }) => rule)).not.toContain('unused-dependency');
  });

  it('reports nothing for a tidy module', () => {
    expect(tidyFindings(root, '')).toEqual([]);
  });
});

describe('running go mod tidy', () => {
  function runTidy(result: { status: number; stdout?: string }) {
    const reportRoot = mkdtempSync(path.join(root, 'run-'));
    tidy(createGoContext({ projectRoot: root, reportRoot, environment: {}, spawn: () => result }));
    return readFileSync(path.join(reportRoot, 'tidy.diff'), 'utf8');
  }

  it('keeps the diff of a module that is not tidy', () => {
    expect(runTidy({ status: 1, stdout: DIFF })).toBe(DIFF);
  });

  it('fails when it exits with an error instead of a diff', () => {
    expect(() => runTidy({ status: 1, stdout: 'go: no module' })).toThrow('go mod exited 1');
  });

  it('keeps an empty diff when go mod tidy prints nothing', () => {
    expect(runTidy({ status: 0 })).toBe('');
  });

  it('reads a go.mod difference that no other file follows', () => {
    const only = DIFF.slice(0, DIFF.indexOf('diff current/go.sum'));
    expect(tidyFindings(root, only)).toEqual(tidyFindings(root, DIFF));
  });
});
