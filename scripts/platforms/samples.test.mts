import { chmodSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  temporaryProjectMaker,
  temporaryRootMaker,
} from '../../core/test-support/temporary-roots.mts';
import { platformRunOf } from './compare-runs.mts';
import { createSampleRepository, sampleNamed } from './samples.mts';
import { commandLine, runSample, smokeCommand } from './smoke.mts';

const project = temporaryProjectMaker('fake-cli-');
const temporaryRoot = temporaryRootMaker('smoke-output-');

const FAKE_CLI = `
import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
const output = process.argv[process.argv.indexOf('--output') + 1];
mkdirSync(output, { recursive: true });
const finding = { tool: 't', rule: 'r', path: 'src\\\\lib.rs', identity: 'i', classification: 'enforceable' };
writeFileSync(path.join(output, 'findings.json'), JSON.stringify([finding, null]));
writeFileSync(path.join(output, 'tool-errors.json'), JSON.stringify([{ snapshot: 'head', tool: 't', message: 'm' }]));
process.exitCode = process.argv.includes('--all') ? 0 : 1;
`;
const KILLED_CLI = "process.kill(process.pid, 'SIGKILL');\n";

function cliNamed(source: string): string {
  return path.join(project({ 'cli.mjs': source }), 'cli.mjs');
}

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('a sample repository', () => {
  it.each(['typescript', 'maven'])('copies and commits the %s sample', (name) => {
    const repository = createSampleRepository(name);

    repository.change();

    expect(existsSync(path.join(repository.root, '.git'))).toBe(true);
    repository.remove();
    expect(existsSync(repository.root)).toBe(false);
  });

  it('installs the packages asked for instead of linking the repository ones', () => {
    const tool = project({ 'package.json': '{"name":"local-tool","version":"1.0.0"}' });

    const repository = createSampleRepository('rust', [tool]);

    expect(existsSync(path.join(repository.root, 'node_modules/local-tool'))).toBe(true);
    repository.remove();
  });

  it('builds the Python environment with uv', () => {
    const bin = project({ uv: '#!/bin/sh\necho "$@" >> "$UV_LOG"\n' });
    chmodSync(path.join(bin, 'uv'), 0o755);
    const log = path.join(temporaryRoot(), 'uv.log');
    writeFileSync(log, '');
    vi.stubEnv('PATH', `${bin}${path.delimiter}${process.env['PATH'] ?? ''}`);
    vi.stubEnv('UV_LOG', log);

    createSampleRepository('python').remove();

    const commands = readFileSync(log, 'utf8')
      .trimEnd()
      .split('\n')
      .map((line) => line.split(' ').slice(0, 2));
    expect(commands).toEqual([
      ['venv', '-q'],
      ['pip', 'install'],
    ]);
  });

  it('builds the Kotlin sample with the version asked for, and no other sample', () => {
    const repository = createSampleRepository('kotlin', [], '1.9.25');

    const build = readFileSync(path.join(repository.root, 'build.gradle.kts'), 'utf8');
    expect(
      [
        ...build.matchAll(/kotlin\("jvm"\) version "[^"]+"|kotlinx-coroutines-core:[\d.]+/gu),
      ].flat(),
    ).toEqual(['kotlin("jvm") version "1.9.25"', 'kotlinx-coroutines-core:1.8.1']);
    repository.remove();
    expect(() => createSampleRepository('rust', [], '1.9.25')).toThrow('Only the kotlin sample');
  });

  it('names the samples when asked for another', () => {
    expect(() => sampleNamed('cobol')).toThrow('Unknown sample cobol; choose one of typescript');
  });
});

describe('a smoke run', () => {
  it('runs the CLI on the sample before and after its change and keeps the reports', () => {
    const output = temporaryRoot();

    smokeCommand(['rust', '--output', output, '--cli', cliNamed(FAKE_CLI)]);

    const run = platformRunOf(JSON.parse(readFileSync(path.join(output, 'rust.json'), 'utf8')));
    expect([run.all.exitCode, run.change.exitCode]).toEqual([0, 1]);
    expect(run.all.toolErrors).toEqual(['["head","t","crash"]']);
    expect(run.change.findings).toEqual([]);
    expect(existsSync(path.join(output, 'rust-reports/all/findings.json'))).toBe(true);
  });

  it('records no exit code for a CLI that is killed', () => {
    const run = runSample({
      sample: 'rust',
      runtime: 'node',
      cli: cliNamed(KILLED_CLI),
      reportsDirectory: undefined,
    });

    expect([run.all.exitCode, run.all.findings]).toEqual([undefined, []]);
  });

  it('fails when the runtime cannot be started', () => {
    const launch = { sample: 'rust', runtime: 'node', node: '/no/such/node' };

    expect(() => runSample({ ...launch, reportsDirectory: undefined })).toThrow('ENOENT');
  });

  it('runs the CLI that the installed package brings', () => {
    const installed = project({
      'package.json': '{"name":"nitpicker","version":"1.0.0"}',
      'core/cli.mjs': FAKE_CLI,
    });
    const launch = { sample: 'rust', runtime: 'node', packages: [installed] };

    const run = runSample({ ...launch, reportsDirectory: undefined });

    expect(run.change.exitCode).toBe(1);
  });

  it('refuses a runtime it does not know', () => {
    expect(() => commandLine('bun')).toThrow('Unknown runtime bun');
    expect(() => {
      smokeCommand(['--runtime', 'bun']);
    }).toThrow('choose one of node,deno');
    expect(commandLine('deno', { cli: 'cli.mjs' })).toEqual(['deno', 'run', '-A', 'cli.mjs']);
  });
});
