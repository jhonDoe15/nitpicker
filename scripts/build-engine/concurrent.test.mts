import { execFileSync, spawn } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../shared/test-support/temp-projects.mts';

const project = useTempProjects('concurrent-engine-');
const moduleUrl = pathToFileURL(path.join(import.meta.dirname, 'build-engine.mts')).href;
const script = `
import { appendFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { prepareEngine } from ${JSON.stringify(moduleUrl)};
const root = process.argv[1];
process.stdout.write('requesting\\n');
prepareEngine(root, {
  environment: {},
  compiler: () => 'rustc test\\nhost: test-host\\n',
  compile: ({ targetDirectory }) => {
    appendFileSync(path.join(root, 'compiled'), 'compiled\\n');
    process.stdout.write('building\\n');
    readFileSync(0, 'utf8');
    const release = path.join(targetDirectory, 'test-host', 'release');
    mkdirSync(release, { recursive: true });
    const name = ${JSON.stringify(process.platform === 'win32' ? 'nitpicker-engine.exe' : 'nitpicker-engine')};
    writeFileSync(path.join(release, name), 'engine');
  },
});
process.stdout.write('ready\\n');
`;

function request(root: string) {
  const child = spawn(process.execPath, ['--input-type=module', '-e', script, root]);
  let output = '';
  let errors = '';
  child.stdout.on('data', (chunk: Buffer) => {
    output += chunk.toString();
  });
  child.stderr.on('data', (chunk: Buffer) => {
    errors += chunk.toString();
  });
  const completed = new Promise<string>((resolve, reject) => {
    child.on('error', reject);
    child.on('exit', (code) => {
      if (code === 0) {
        resolve(output);
      } else {
        reject(new Error(errors));
      }
    });
  });
  function until(text: string): Promise<void> {
    if (output.includes(text)) {
      return Promise.resolve();
    }
    return new Promise((resolve, reject) => {
      function check() {
        if (output.includes(text)) {
          child.stdout.off('data', check);
          resolve();
        }
      }
      child.stdout.on('data', check);
      completed.then(() => {
        check();
        reject(new Error(`Missing ${text}`));
      }, reject);
    });
  }
  return { child, completed, until };
}

describe('concurrent worktree engine builds', () => {
  it('lets one process compile while another waits for the same cached binary', async () => {
    const root = project({
      '.github/actions/engine/key/action.yml':
        "runs:\n  steps:\n    - env:\n        SOURCES: hashFiles('engine/src/**')\n",
      'engine/src/main.rs': 'source',
    });
    const git = (...args: string[]) => execFileSync('git', args, { cwd: root });
    git('init', '-q');
    git('add', '.');
    git(
      '-c',
      'user.name=contributor',
      '-c',
      'user.email=contributor@users.noreply.github.com',
      'commit',
      '-qm',
      'fixture',
    );
    const other = path.join(root, 'other');
    git('worktree', 'add', '--quiet', '--detach', other);
    const first = request(root);
    try {
      await first.until('building');
      const second = request(other);
      try {
        await second.until('requesting');
        first.child.stdin.end('finish');
        second.child.stdin.end('finish');
        const outputs = await Promise.all([first.completed, second.completed]);
        expect(outputs.every((output) => output.includes('ready'))).toBe(true);
        expect(readFileSync(path.join(root, 'compiled'), 'utf8')).toBe('compiled\n');
        expect(existsSync(path.join(other, 'compiled'))).toBe(false);
      } finally {
        second.child.kill();
      }
    } finally {
      first.child.kill();
    }
  });
});
