import { chmodSync, mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { writeEngineReport } from './engine-report.mts';

const folders: string[] = [];

afterEach(() => {
  for (const folder of folders.splice(0)) {
    rmSync(folder, { recursive: true, force: true });
  }
});

const ECHO = `
const { readFileSync, writeFileSync } = require('node:fs');
const [command, , request, , out] = process.argv.slice(2);
const { files, ...asked } = JSON.parse(readFileSync(request, 'utf8'));
writeFileSync(out, JSON.stringify({ command, asked, files: JSON.parse(readFileSync(files, 'utf8')) }));
`;

function project(engine: string) {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-report-')));
  folders.push(root);
  const files = {
    'policy.json': '{"layout":{"testRoots":["test","e2e"]}}',
    'app/src/a.ts': '',
    'app/src/node_modules/p/a.ts': '',
    'app/test/a.md': '',
    'engine.cjs': `#!${process.execPath}\n${engine}`,
  };
  for (const [file, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), text);
  }
  chmodSync(path.join(root, 'engine.cjs'), 0o755);
  return root;
}

async function reported(engine: string, facts?: () => Record<string, unknown>) {
  const root = project(engine);
  const written = { stdout: '', stderr: '' };
  const policy = path.join(root, 'policy.json');
  const status = await writeEngineReport(
    {
      runner: 'structure',
      analyzerName: 'mine',
      projectRoot: path.join(root, 'app'),
      liveProjectRoot: '/live',
      failurePrefix: 'Adapter failed',
      environment: { NITPICKER_ENGINE: path.join(root, 'engine.cjs'), NITPICKER_POLICY: policy },
      ...(facts === undefined ? {} : { facts }),
    },
    {
      stdout: { write: (text) => (written.stdout += text) },
      stderr: { write: (text) => (written.stderr += text) },
    },
  );
  return { ...written, status, root, policy };
}

describe('writeEngineReport', () => {
  it('asks the engine for the whole report and hands it on', async () => {
    const { status, stdout, root, policy } = await reported(ECHO, () => ({ stories: ['a'] }));

    expect(status).toBe(0);
    expect(JSON.parse(stdout)).toEqual({
      command: 'typescript-runner',
      asked: {
        runner: 'structure',
        analyzer: 'mine',
        projectRoot: path.join(root, 'app'),
        liveProjectRoot: '/live',
        policy,
        facts: { stories: ['a'] },
      },
      files: {
        all: ['src/a.ts', 'test/a.md'],
        roots: { src: ['src/a.ts'], test: ['test/a.md'] },
        missing: ['e2e'],
      },
    });
  });

  it('fails with what the engine said', async () => {
    const said = "process.stderr.write('nitpicker-engine: no such rule\\n'); process.exit(2);";
    const { status, stdout, stderr } = await reported(said);

    expect({ status, stdout }).toEqual({ status: 2, stdout: '' });
    expect(stderr.split(/\n|\. /u)[0]).toBe('Adapter failed: no such rule');
  });
});
