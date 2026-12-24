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
    valid(
      `${CP} ${TMP} export const stage = (root) => execFileSync('git', ['add', 'a'], { cwd: root });`,
      'src/stage.ts',
    ),
    ...[
      "['branch', '--format', '%(refname)']",
      "['branch', '--sort', 'committerdate']",
      "['branch', '--no-contains', 'HEAD']",
      "['tag', '--sort', 'version:refname']",
      "['tag', '-v', 'v1']",
      "['tag', '-n1']",
      "['config', '--type', 'bool', 'core.bare']",
      "['config', '--default', 'x', 'a.b']",
      "['config', 'get', 'user.name']",
      "['config', '-f', '/tmp/f', 'a.b', 'c']",
      "['config', '--file=/tmp/f', 'a.b', 'c']",
      "['clean', '-n']",
      "['apply', '--check', 'p.diff']",
      "['push', '--dry-run']",
    ].map((args) => valid(`${CP} execFileSync('git', ${args}, { cwd: dir });`)),
    valid(`${CP} execSync('git config user.name 2>/dev/null', { cwd: dir });`),
    valid(`${CP} execSync('git branch 2>&1', { cwd: dir });`),
    valid(`${CP} execSync('git tag >tags.txt', { cwd: dir });`),
    valid(`${CP} execSync('git -C /x log && git commit -m y');`),
    valid(`${CP} const root = process.cwd(); execFileSync('git', ['add', '.'], { cwd: root });`),
    valid(`${CP} execFileSync('git', ['add', '.'], { cwd: '.' });`),
    valid(`${CP} execFileSync('git', ['add', '.'], { cwd: undefined });`),
    valid(`${CP} execFileSync('git', ['config', '--get', 'user.name'], { cwd: dir });`),
    valid(`${CP} execFileSync('git', ['config', 'user.name'], { cwd: dir });`),
    valid(`${CP} execFileSync('git', ['notes', 'prune', '-n'], { cwd: dir });`),
    valid(`${CP} execFileSync('npm', ['init', 'git'], { cwd: dir });`),
    valid(`${CP} execSync(gitLine(), { cwd: dir });`),
    valid(`import { fork } from 'node:child_process'; fork('git', ['init'], { cwd: dir });`),
    ...[
      'stash list',
      'stash show',
      'worktree list',
      'reflog show',
      'submodule',
      'symbolic-ref HEAD',
    ].map((read) => valid(`${CP} execSync('git ${read}', { cwd: dir });`)),
    valid(`${CP} execFileSync('git', ['replace', '--format', 'long'], { cwd: dir });`),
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
    valid(`${CP} execFileSync('git', ['init', '--bare', dir]);`),
    valid(`${CP} execFileSync('git', ['--git-dir', other, 'tag', 'v1'], { cwd: dir });`),
    valid(`${CP} execFileSync('git', ['-C', '.', 'add', 'a']);`),
    valid(`${CP} execFileSync('git', ['clean', '-dn'], { cwd: dir });`),
    valid(`${CP} execFileSync('git', ['replace', '--list'], { cwd: dir });`),
    valid(`${CP} scrubGitEnvironment(); execFileSync('git', ['init'], { cwd: dir });`),
    valid(
      `${EXECA} await execa('git', ['init'], { cwd: dir, env: { LANG: 'C' }, extendEnv: false });`,
    ),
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
    invalid(`${CP} execFileSync('git', ['init', dir]);`),
    invalid(`${CP} execFileSync('git', ['init', '--bare'], { cwd: dir });`),
    invalid(`${CP} execFileSync('git', ['replace', 'a', 'b'], { cwd: dir });`),
    invalid(`${CP} execFileSync('git', ['symbolic-ref', '-d', 'HEAD'], { cwd: dir });`),
    invalid(
      `${CP} function unsetGitEnvIsReported() {} execFileSync('git', ['add', 'a'], { cwd: dir });`,
    ),
    invalid(`${CP} setGitEnv(); execFileSync('git', ['init'], { cwd: dir });`),
    invalid(`${CP} execFileSync('git', ['init', '-q', '-b', 'main', dir], { timeout: 1 });`),
    invalid(`${CP} execFileSync('git', ['tag', '-a', 'v1', '-m', 'x'], { cwd: dir });`),
    invalid(`${CP} execFileSync('git', ['branch', '-r', '-d', 'origin/x'], { cwd: dir });`),
    invalid(`${CP} execFileSync('git', ['--git-dir', gitDir, 'commit'], { cwd: dir });`),
    invalid(`${CP} execSync('git init; git config user.name a', { cwd: dir });`),
    invalid(`${CP} execFileSync('git', ['config', 'core.commentChar', '-'], { cwd: dir });`),
    invalid(`${CP} execFileSync('/usr/bin/git', ['init'], { cwd: dir });`),
    invalid(`${CP} execSync('/usr/bin/git init', { cwd: dir });`),
    ...[
      'remote set-branches origin x',
      'remote set-head origin -a',
      'remote update',
      'stash',
      'worktree prune',
      'reflog expire',
      'submodule sync',
      'symbolic-ref HEAD x',
    ].map((edit) => invalid(`${CP} execSync('git ${edit}', { cwd: dir });`)),
    invalid(`${CP} execSync(\`cd \${dir} && git init\`);`),
    invalid(`${CP} execSync('LANG=C git commit -m x', { cwd: dir });`),
    invalid(`${CP} execSync('git commit -m x 2>&1', { cwd: dir });`),
    invalid(
      `${CP} const env = { ...process.env, X: '1' }; execFileSync('git', ['init'], { cwd: dir, env });`,
    ),
    invalid(`${CP} execFileSync('git', ['init'], { cwd: dir, env: undefined });`),
    invalid(
      "import { execFile } from 'node:child_process'; execFile('git', ['-C', dir, 'commit'], done);\n".replace(
        'done',
        '() => {}',
      ),
    ),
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
    invalid(`${EXECA} await execa('git', ['init'], { cwd, env: { LANG: 'C' }, extendEnv: true });`),
    invalid(
      "import { execaCommandSync } from 'execa'; execaCommandSync('git init', { cwd });",
      'packages/testing/src/dir.ts',
    ),
  ],
});

const SPAWN = "import { spawnSync } from 'node:child_process';";

tester.run('no-inherited-git-environment: which git commands write', rule, {
  valid: [
    ...[
      "['remote']",
      "['remote', 'get-url', 'origin']",
      "['stash', 'list']",
      "['stash', 'show']",
      "['worktree', 'list']",
      "['symbolic-ref', 'HEAD']",
      "['notes']",
      "['notes', 'show']",
      "['reflog', 'show']",
      "['submodule', 'status']",
    ].map((args) => valid(`${CP} execFileSync('git', ${args}, { cwd: dir });`)),
    valid(`${CP} execSync('', { cwd: 'git' });`),
    valid(`${CP} execSync(gitCommand, { cwd: dir });`),
    valid(`${CP} execFileSync('hg', ['init', 'git'], { cwd: dir });`),
    valid(`${SPAWN} spawnSync('git', { cwd: dir });`),
    valid(`${CP} execFileSync('git', ['add', '.'], { [folder()]: dir });`),
  ],
  invalid: [
    ...[
      "['remote', 'add', 'origin', url]",
      "['stash']",
      "['worktree', 'add', 'x']",
      "['symbolic-ref', 'HEAD', 'refs/heads/x']",
      "['notes', 'add']",
      "['reflog', 'expire']",
      "['submodule', 'update']",
      "['add', , 'x']",
    ].map((args) => invalid(`${CP} execFileSync('git', ${args}, { cwd: dir });`)),
    invalid(`${CP} execSync('git init && git status', { cwd: dir });`),
    invalid(`${CP} execSync('GIT=1; git init', { cwd: dir });`),
    invalid(`${CP} execFileSync('git', ['init'], { 'cwd': dir });`),
    invalid(`${CP} ${TMP} execFileSync('git', [command], { cwd: dir });`),
    invalid(`${SPAWN} spawnSync('git', ['init'], { cwd: dir });`),
  ],
});
