import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryRootMaker, writeFiles } from '../../../java/__tests__/temporary-roots.mts';
import { cargoDeny, parseDenyOutput, type DenyDiagnostic } from './cargo-deny.mts';
import { denyFindings } from './deny-findings.mts';
import { replyingContext } from '../test-support/cargo-messages.mts';

const temporaryRoot = temporaryRootMaker('rust-deny-');

function diagnosticLine(fields: object): string {
  return JSON.stringify({ type: 'diagnostic', fields });
}

const ADVISORY = diagnosticLine({
  code: 'vulnerability',
  severity: 'error',
  message: 'Potential segfault in the time crate',
  advisory: { id: 'RUSTSEC-2020-0071', package: 'time' },
  graphs: [{ Krate: { name: 'time', version: '0.1.40' } }],
});
const DUPLICATE = diagnosticLine({
  code: 'duplicate',
  severity: 'error',
  message: "found 2 duplicate entries for crate 'itoa'",
  graphs: [
    { Krate: { name: 'itoa', version: '0.4.8' } },
    { Krate: { name: 'itoa', version: '1.0.11' } },
  ],
});
const SUMMARY = JSON.stringify({ type: 'summary', fields: {} });
const LOCK =
  '[[package]]\nname = "time"\nversion = "0.1.40"\n\n[[package]]\nname = "itoa"\nversion = "0.4.8"\n';

function project(): string {
  const root = temporaryRoot();
  writeFiles(root, {
    'Cargo.toml': '[package]\nname = "shop"\n\n[dependencies]\ntime = "=0.1.40"\n',
    'Cargo.lock': LOCK,
  });
  return root;
}

function workspaceOf(root: string) {
  return {
    workspaceRoot: root,
    packages: [
      { name: 'shop', manifestPath: path.join(root, 'Cargo.toml'), edition: '2021', targets: [] },
    ],
  };
}

function rows(diagnostics: readonly DenyDiagnostic[], root: string, baselineRoot?: string) {
  return denyFindings(diagnostics, {
    snapshot: { projectRoot: root, snapshot: 'head', baselineRoot },
    workspace: workspaceOf(root),
  }).map(({ rule, path: file, location, identity, classification }) => ({
    rule,
    file,
    line: location?.line,
    identity,
    classification,
  }));
}

describe('cargo-deny', () => {
  it("runs the preset's checks with its own config when the project has none", () => {
    const root = project();
    const { context, calls } = replyingContext(root, {
      status: 1,
      stdout: '',
      stderr: `${ADVISORY}\n${SUMMARY}\n`,
    });

    expect(cargoDeny({ ...context, targetDirectory: root }, workspaceOf(root))).toHaveLength(1);
    expect(calls[0]).toEqual([
      'deny',
      '--format',
      'json',
      '--color',
      'never',
      '--workspace',
      '--config',
      path.join(root, 'nitpicker-deny.toml'),
      'check',
      'advisories',
      'bans',
      'sources',
    ]);
  });

  it("runs every check of the project's own deny.toml", () => {
    const root = project();
    writeFiles(root, { 'deny.toml': '[licenses]\nallow = ["MIT"]\n' });
    const { context, calls } = replyingContext(root, {
      status: 0,
      stdout: '',
      stderr: `${SUMMARY}\n`,
    });

    cargoDeny(context, workspaceOf(root));

    expect(calls[0]?.slice(-3)).toEqual(['--config', path.join(root, 'deny.toml'), 'check']);
  });

  it('fails when cargo-deny ends without its summary', () => {
    const root = project();
    const { context } = replyingContext(root, {
      status: 101,
      stdout: '',
      stderr: 'error: no such command: `deny`',
    });

    expect(() => cargoDeny({ ...context, targetDirectory: root }, workspaceOf(root))).toThrow(
      'cargo install cargo-deny --locked',
    );
  });

  it('places a direct dependency on its Cargo.toml line and a locked one on Cargo.lock', () => {
    const root = project();

    expect(rows(parseDenyOutput(`${ADVISORY}\n${DUPLICATE}\n${SUMMARY}`), root)).toEqual([
      {
        rule: 'vulnerability',
        file: 'Cargo.toml',
        line: 5,
        identity: 'vulnerability:RUSTSEC-2020-0071:time@0.1.40',
        classification: 'enforceable',
      },
      {
        rule: 'duplicate',
        file: 'Cargo.lock',
        line: 6,
        identity: 'duplicate::itoa',
        classification: 'enforceable',
      },
    ]);
  });

  it('keeps an advisory on a crate version the base already locked from failing the change', () => {
    const root = project();
    const base = temporaryRoot();
    writeFiles(base, { 'Cargo.lock': LOCK });

    const [advisory] = rows(parseDenyOutput(ADVISORY), root, base);

    expect(advisory?.classification).toBe('descriptive');
  });

  it('tells two yanked versions of one crate apart', () => {
    const yanked = (version: string) =>
      diagnosticLine({
        code: 'yanked',
        severity: 'error',
        message: 'detected yanked crate',
        graphs: [{ Krate: { name: 'itoa', version } }],
      });

    const identities = rows(parseDenyOutput(`${yanked('0.4.8')}\n${yanked('1.0.11')}`), project());

    expect(identities.map(({ identity }) => identity)).toEqual([
      'yanked::itoa@0.4.8',
      'yanked::itoa@1.0.11',
    ]);
  });

  it('fails when only a diagnostic message mentions the summary', () => {
    const root = project();
    const mention = diagnosticLine({ code: 'x', severity: 'error', message: '"type":"summary"' });
    const { context } = replyingContext(root, { status: 1, stdout: '', stderr: mention });

    expect(() => cargoDeny({ ...context, targetDirectory: root }, workspaceOf(root))).toThrow(
      'cargo deny exited 1:',
    );
  });
});
