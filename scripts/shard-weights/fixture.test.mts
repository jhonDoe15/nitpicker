import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { CONSUMER_SOURCE, generatedModule } from './fixture-sources.mts';
import { buildFixture, shellWith } from './fixture.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-fixture-test-'));

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function recordingShell() {
  const commands: string[] = [];
  const committed: string[] = [];
  const checked = (cwd: string, executable: string, args: readonly string[]) => {
    commands.push([executable, ...args.slice(0, 2)].join(' '));
    if (args.includes('commit') && cwd.endsWith('consumer')) {
      committed.push(readFileSync(path.join(cwd, 'src/main/example.ts'), 'utf8'));
    }
    return '';
  };
  return { commands, committed, shell: { ...shellWith(process.env), checked } };
}

function read(folder: string, file: string): string {
  return readFileSync(path.join(root, folder, file), 'utf8');
}

describe('the fixture a measurement runs on', () => {
  it('commits a baseline and then edits the measured file of a consumer project', () => {
    const { commands, committed, shell } = recordingShell();

    buildFixture('consumer', path.join(root, 'consumer'), shell);

    expect(commands).toEqual([
      'npm pack --pack-destination',
      'git init -b',
      'npx --yes npm@11',
      'git add .',
      'git -c user.name=Weights',
      'git switch -c',
    ]);
    expect(committed).toEqual([CONSUMER_SOURCE]);
    expect(read('consumer', 'src/main/example.ts')).toBe(
      `${CONSUMER_SOURCE}\nexport const measuredChange0 = 0;\n`,
    );
    expect(JSON.parse(read('consumer', 'package.json'))).toHaveProperty(
      'name',
      'nitpicker-weights-consumer',
    );
  });

  it('writes forty modules and edits two of them for the generated project', () => {
    buildFixture('generated', path.join(root, 'generated'), recordingShell().shell);

    expect(existsSync(path.join(root, 'generated', 'src/main/feature39/rules.test.ts'))).toBe(true);
    expect(read('generated', 'src/main/feature1/rules.ts')).toBe(
      `${generatedModule(1)}\nexport const measuredChange1 = 1;\n`,
    );
    expect(read('generated', 'src/main/feature2/rules.ts')).toBe(generatedModule(2));
  });

  it('copies its own sources, without the tests that need the package around them', () => {
    buildFixture('self', path.join(root, 'self'), recordingShell().shell);

    const copied = 'src/main/nitpicker';
    const edited = [
      'core/diff/sharding/sharding.mts',
      'languages/typescript/preset/layout.mts',
      'core/tooling/policy-links.mts',
    ];
    expect(edited.map((file) => read('self', `${copied}/${file}`))).toEqual(
      edited.map(
        (file, index) =>
          `${readFileSync(path.join(import.meta.dirname, '../..', file), 'utf8')}\nexport const measuredChange${String(index)} = ${String(index)};\n`,
      ),
    );
    const present = [
      'core/diff/sharding/sharding.test.mts',
      'scripts/json/fields.mts',
      'core/installed.test.mts',
      'core/snapshot/run-snapshot.test.mts',
      'languages/typescript/preset/coupling/coupling-policy.test.mts',
      'languages/typescript/preset/fixtures',
    ].map((file) => existsSync(path.join(root, 'self', copied, file)));
    expect(present).toEqual([true, true, false, false, false, false]);
  });
});

describe('the shell of a measurement', () => {
  const shell = shellWith(process.env);

  it('gives back the trimmed output of a command that succeeds', () => {
    expect(shell.checked(root, process.execPath, ['-p', '1'])).toBe('1');
  });

  it('fails with the output of a command that fails', () => {
    const script = 'console.error("broken"); process.exit(1)';

    expect(() => shell.checked(root, process.execPath, ['-e', script])).toThrow(/failed\nbroken/u);
  });

  it('fails when the command cannot start', () => {
    expect(() => shell.run(root, path.join(root, 'missing'), [])).toThrow('ENOENT');
  });
});
