import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { CONSUMER_SOURCE, convertToTypeScript, generatedModule } from './fixture-sources.mts';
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

describe('turning the sources into TypeScript', () => {
  it('renames the .mjs files and the imports that name them', () => {
    const sources = path.join(root, 'sources');
    mkdirSync(path.join(sources, 'inner'), { recursive: true });
    writeFileSync(path.join(sources, 'inner', 'a.mjs'), "import './b.mjs';\n");
    writeFileSync(path.join(sources, 'kept.json'), '"a.mjs"\n');

    convertToTypeScript(sources);

    expect(read('sources', 'inner/a.ts')).toBe("import './b.ts';\n");
    expect(read('sources', 'kept.json')).toBe('"a.mjs"\n');
  });
});
