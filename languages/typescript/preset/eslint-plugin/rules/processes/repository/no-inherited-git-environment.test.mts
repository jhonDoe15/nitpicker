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

const INIT = "execFileSync('git', ['init'], { cwd: dir, env });";
const PLAIN = "execFileSync('git', ['add', 'a'], { cwd: dir, env: { ...process.env } });";
const SPREAD = 'const env = { ...process.env };';

const cleanedCalls = [
  `const env = Object.fromEntries(Object.entries(process.env).filter(([k]) => !k.startsWith('GIT_'))); ${INIT}`,
  `const env = { ...process.env, GIT_DIR: undefined, GIT_INDEX_FILE: undefined }; ${INIT}`,
  "execFileSync('git', ['init'], { cwd: dir, env: { ...process.env, GIT_DIR: undefined } });",
  "const options = { cwd: dir, env: { ...process.env, GIT_DIR: undefined } }; execFileSync('git', ['init'], options);",
  `const unset = { GIT_DIR: undefined }; const env = { ...process.env, ...unset }; ${INIT}`,
  `const unset = () => ({ GIT_DIR: undefined }); const env = { ...process.env, ...unset() }; ${INIT}`,
  `${SPREAD} delete env.GIT_DIR; ${INIT}`,
  `${SPREAD} env.GIT_DIR = undefined; ${INIT}`,
  `${SPREAD} for (const name of ['GIT_DIR', 'GIT_INDEX_FILE']) { delete env[name]; } ${INIT}`,
  `${SPREAD} Object.keys(env).forEach((name) => { if (name.startsWith('GIT_')) { Reflect.deleteProperty(env, name); } }); ${INIT}`,
  `${SPREAD} Object.assign(env, { GIT_DIR: undefined }); ${INIT}`,
  `function drop(all) { delete all.GIT_DIR; } ${SPREAD} drop(env); ${INIT}`,
  "execSync('env -u GIT_DIR git init', { cwd: dir });",
  "import { withoutGitEnv } from './h.js'; execFileSync('git', ['init'], { cwd: dir, env: { ...process.env, ...withoutGitEnv() } });",
  `${SPREAD} for (const name of variables) { env[name] = undefined; } note('GIT_DIR'); ${INIT}`,
];

tester.run('no-inherited-git-environment: a call is judged by its own environment', rule, {
  valid: [
    ...cleanedCalls.map((code) => valid(`${CP} ${code}`)),
    ...[
      'delete process.env.GIT_DIR;',
      "delete process.env['GIT_DIR'];",
      "for (const name of ['GIT_DIR']) { delete process.env[name]; }",
      "Reflect.deleteProperty(process.env, 'GIT_DIR');",
      'const { env } = process; const all = process.env; delete all.GIT_DIR;',
      "process.env = { ...process.env, GIT_DIR: '' };",
      'process.env = withoutGitEnv(process.env);',
      "for (const name of ['GIT_DIR']) { process.env[name] = ''; }",
      'process.env.GIT_DIR = other;',
      "Object.assign(process.env, { GIT_DIR: '' });",
      'function drop(all) { delete all.GIT_DIR; } drop(process.env);',
      "vi.stubEnv('GIT_DIR', undefined);",
      "for (const name of ['GIT_DIR']) { vi.stubEnv(name, undefined); }",
      'beforeAll(() => scrubGitEnvironment());',
      'await tools.unset_git_env();',
    ].map((code) => valid(`${CP} ${PLAIN} ${code}`)),
  ],
  invalid: [
    ...cleanedCalls.map((code) => invalid(`${CP} ${code} ${PLAIN}`)),
    ...[
      '// GIT_DIR points elsewhere under a hook',
      "it('works with GIT_DIR set', () => {});",
      "delete process.env['PATH']; const name = 'GIT_DIR';",
      "const PATH = 'PATH'; delete process.env[PATH]; const name = 'GIT_DIR';",
      "process.env.PATH = 'GIT_DIR';",
      "process.env = { ...process.env, HOME: '/h' }; note('GIT_DIR');",
      "const saved = { ...process.env }; process.env = saved; note('GIT_DIR');",
      "process.env[key] = value; note('GIT_DIR');",
      "vi.stubEnv('PATH', 'GIT_DIR');",
      "vi.stubEnv(); use('GIT_DIR');",
      "Object.assign(process.env, { PATH: '' }); use('GIT_DIR');",
      "use(process.env); note('GIT_DIR');",
      "(() => note('GIT_DIR'))(process.env);",
      "const held = withoutGitEnv(process.env); note('GIT_DIR');",
      'delete held; delete held.GIT_DIR;',
      'function withoutGitEnvironment() { return {}; }',
    ].map((code) => invalid(`${CP} ${PLAIN} ${code}\n`)),
    ...[
      `${SPREAD} env.PATH = '/bin'; note('GIT_DIR'); ${INIT}`,
      `${SPREAD} env[key] = '1'; note('GIT_DIR'); ${INIT}`,
      `${SPREAD} commitAll(env); note('GIT_DIR'); ${INIT}`,
      `const more = { ...more }; const env = { ...process.env, ...more, ...load() }; note('GIT_DIR'); ${INIT}`,
    ].map((code) => invalid(`${CP} ${code}`)),
  ],
});
