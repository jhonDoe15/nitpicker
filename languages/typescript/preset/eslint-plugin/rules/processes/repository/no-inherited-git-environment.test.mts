import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-inherited-git-environment.mts';

const tester = typescriptRuleTester();
const CP = "import { execFileSync, execSync, spawn } from 'node:child_process';";
const EXECA = "import { execa } from 'execa';";
const TMP = "import { mkdtempSync } from 'node:fs';";

function valid(code: string, filename = 'test/repo.js') {
  return { code, filename };
}

function invalid(code: string, filename = 'test/repo.js') {
  return { code, filename, errors: [{ messageId: 'inherited' as const }] };
}

tester.run('no-inherited-git-environment', rule, {
  valid: [
    valid(`${CP} execFileSync('git', ['status'], { cwd: dir });`),
    valid(`${CP} execFileSync('git', ['config', '--get', 'user.name'], { cwd: dir });`),
    valid(`${CP} execFileSync('git', ['config', 'user.name'], { cwd: dir });`),
    valid(`${CP} execFileSync('git', ['config', '--global', 'user.name', 'a'], { cwd: dir });`),
    valid(`${CP} execFileSync('git', ['branch', '--show-current'], { cwd: dir });`),
    valid(`${CP} execFileSync('git', ['clone', url, '.'], { cwd: dir });`),
    valid(`${CP} execFileSync('git', ['init']);`),
    valid(`${CP} execFileSync('git', ['init'], { cwd: process.cwd() });`),
    valid(`${CP} execFileSync('git', ['init'], { cwd: dir, env: clean });`),
    valid(`${CP} execFileSync('git', ['init'], { cwd: dir, env: { PATH: '/bin' } });`),
    valid(`${CP} execFileSync('git', ['init'], options);`),
    valid(`${CP} execFileSync('git', ['init'], { ...options, cwd: dir });`),
    valid(`${EXECA} await execa('git', ['init'], { cwd: dir, env, extendEnv: false });`),
    valid(`${CP} delete process.env.GIT_DIR; execFileSync('git', ['init'], { cwd: dir });`),
    valid(
      `${CP} const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !k.startsWith('GIT_'))); execFileSync('git', ['init'], { cwd: dir });`,
    ),
    valid(`${CP} execFileSync('git', args, { cwd: dir });`),
    valid(
      `${CP} ${TMP} const git = (args) => execFileSync('git', args, { cwd: root });`,
      'core/base-tree.ts',
    ),
    valid(`${CP} execFileSync('git', ['init'], { cwd: dir });`, 'src/scaffold.ts'),
    valid("import { execFileSync } from 'other'; execFileSync('git', ['init'], { cwd: dir });"),
    valid(`${CP} execFileSync('hg', ['init'], { cwd: dir });`),
  ],
  invalid: [
    invalid(`${CP} execFileSync('git', ['init'], { cwd: dir });`),
    invalid(`${CP} execFileSync('git', ['init'], { cwd });`, 'src/repo.test.ts'),
    invalid(`${CP} ${TMP} execFileSync('git', ['add', '-A'], { cwd: dir });`, 'scripts/proof.ts'),
    invalid(`${CP} spawn('git', ['-c', 'user.name=a', 'commit', '-m', 'x'], { cwd: dir });`),
    invalid(`${CP} execFileSync('git', ['-C', dir, 'add', 'a']);`),
    invalid(`${CP} execSync('git init -b main', { cwd: dir, stdio: 'pipe' });`),
    invalid(`${CP} execSync('git add a && git commit -m initial', { cwd: dir });`),
    invalid(`${CP} execSync(\`git commit -m \${message}\`, { cwd: dir });`),
    invalid(`${CP} execFileSync('git', ['config', 'commit.gpgsign', false], { cwd: dir });`),
    invalid(`${CP} execFileSync('git', ['tag', 'v1'], { cwd: dir, env: { ...process.env } });`),
    invalid(`${CP} execFileSync('git', ['tag', 'v1'], { cwd: dir, env: process.env });`),
    invalid(`${CP} ${TMP} const git = (...args) => execFileSync('git', args, { cwd: repo });`),
    invalid(`${EXECA} await execa('git', ['init', ...flags], { cwd });`),
    invalid(
      `${CP} execFileSync('git', ['init'], { cwd: dir, env: { ...process.env, GIT_CONFIG_GLOBAL: '/dev/null' } });`,
    ),
    invalid(`${EXECA} await execa('git', ['init'], { cwd, env: { LANG: 'C' } });`),
    invalid(
      "import { execaCommandSync } from 'execa'; execaCommandSync('git init', { cwd });",
      'packages/testing/src/dir.ts',
    ),
  ],
});
