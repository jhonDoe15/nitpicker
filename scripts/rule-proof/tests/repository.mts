import { execFileSync } from 'node:child_process';
import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { insideFolder } from '../../../shared/paths/contained-path.mts';
import { GIT_TIMEOUT_MS } from '../../../shared/processes/deadlines.mts';
import { environmentWithoutGit } from '../../../shared/test-support/environment/git-free-environment.mts';

import { setupOf, type Setup } from '../proof.mts';

const ENGINE = `#!/usr/bin/env node
const fs = require('node:fs');
const path = require('node:path');
const args = process.argv.slice(2);
const after = (flag) => args[args.indexOf(flag) + 1];
const known = ['bug', 'todo'];
if (args[0] === 'list-rules') {
  const typed = { id: 'typed-only', group: 'typescript-typed' };
  const listed = args.includes('rust') ? [] : [...known.map((id) => ({ id, group: 'engine' })), typed];
  process.stdout.write(JSON.stringify(listed));
  process.exit(0);
}
if (args.includes('effects')) {
  const [module] = JSON.parse(fs.readFileSync(args[args.indexOf('effects') + 1], 'utf8')).modules;
  const row = { rule: 'bug', className: 'p.A', fileName: 'A.java', line: 2 };
  fs.writeFileSync(module.output, JSON.stringify({ violations: [row], handBacks: [] }));
  process.exit(0);
}
if (args.includes('--rules') && after('--rules').split(',').includes('typed-only')) {
  if (!args.includes('--project')) process.exit(2);
  const project = JSON.parse(fs.readFileSync(after('--project'), 'utf8'));
  const { paths, types } = project.compilerOptions;
  const declared = fs.readFileSync('node_modules/@types/lib/index.d.ts', 'utf8').trim();
  const message = JSON.stringify({ compiler: after('--compiler'), files: project.files, paths, types, declared });
  const finding = { file: project.files[0], rule: 'typed-only', line: 1, column: 1, message };
  fs.writeFileSync(after('--out'), JSON.stringify({ findings: [finding], handBacks: [] }));
  process.exit(0);
}
const provided = args.includes('--main-classpath') && after('--main-classpath').split(path.delimiter)
  .some((jar) => fs.readFileSync(jar, 'utf8') === 'PROVIDER');
const rules = args.includes('--rules') ? after('--rules').split(',') : known;
const findings = [];
const handBacks = [];
for (const file of fs.readFileSync(after('--files'), 'utf8').split('\\n').filter(Boolean)) {
  const [read] = file.split('\\t');
  if (!/\\.(java|rs|ts|sql)$/.test(read)) continue;
  fs.readFileSync(read, 'utf8').split('\\n').forEach((text, index) => {
    if (text.includes('UNREADABLE')) handBacks.push({ file, reason: 'no-types', rules: ['*'] });
    if (text.includes('UNTYPED') && rules.includes('todo')) handBacks.push({ file, reason: 'no-types', rules: ['todo'] });
    if (text.includes('UNANSWERED') && rules.includes('todo')) handBacks.push({ file, reason: 'not-answered', rules: ['todo'] });
    for (const rule of rules) {
      if (!provided && text.includes(rule.toUpperCase())) {
        findings.push({ file: read, rule, line: index + 1, column: 1, message: rule + ' here' });
      }
    }
  });
}
fs.writeFileSync(after('--out'), JSON.stringify({ findings, handBacks }));
`;

const GATE = `
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
const args = process.argv.slice(2);
const out = args[args.indexOf('--output') + 1];
mkdirSync(out, { recursive: true });
const file = 'src/p/A.java';
const found = (existsSync(file) ? readFileSync(file, 'utf8') : '').split('\\n').flatMap((text, index) =>
  text.includes('BUG')
    ? [
        { tool: 'outside', rule: 'seen', path: file, message: 'seen in ' + process.cwd() + '/' + file, location: { line: index + 1 } },
        { tool: 'engine', rule: 'bug', path: file, message: 'the proven rule', location: { line: index + 1 } },
      ]
    : [],
);
const broken = existsSync('BROKEN');
writeFileSync(path.join(out, 'findings.json'), JSON.stringify(found));
writeFileSync(path.join(out, 'tool-errors.json'), JSON.stringify(broken ? [{ tool: 'outside' }] : []));
process.exit(broken ? 2 : 1);
`;

const EXECUTABLE = 0o755;
const ENGINE_NAME = 'engine';

export type Repository = {
  readonly root: string;
  readonly url: string;
  readonly commit: (files: Readonly<Record<string, string | undefined>>) => string;
  readonly setup: (printed?: string[]) => Setup;
  readonly remove: () => void;
};

function writeFiles(repo: string, files: Readonly<Record<string, string | undefined>>): void {
  for (const [file, text] of Object.entries(files)) {
    const target = insideFolder(repo, file, 'repository file');
    mkdirSync(path.dirname(target), { recursive: true });
    if (text === undefined) {
      rmSync(target);
    } else {
      writeFileSync(target, text);
    }
  }
}

function setupIn(root: string, printed: string[]): Setup {
  const found = setupOf(root, path.join(root, ENGINE_NAME), path.join(root, 'cache'));
  const engine = { ...found.engine, compiler: 'tsc' };
  return { ...found, engine, print: (text) => printed.push(text) };
}

export function executable(folder: string, name: string, script: string): string {
  const file = insideFolder(folder, name, 'tool');
  writeFileSync(file, script);
  chmodSync(file, EXECUTABLE);
  return file;
}

export function repository(): Repository {
  const root = mkdtempSync(`${tmpdir()}${path.sep}rule-proof-test-`);
  const repo = path.join(root, 'repo');
  mkdirSync(repo);
  function git(...args: string[]): string {
    const identity = ['-c', 'user.name=test', '-c', 'user.email=test@example.invalid'];
    return execFileSync('git', ['-C', repo, ...identity, ...args], {
      encoding: 'utf8',
      env: environmentWithoutGit(),
      timeout: GIT_TIMEOUT_MS,
    }).trim();
  }
  git('init', '--quiet');
  git('config', 'uploadpack.allowFilter', 'true');
  git('config', 'uploadpack.allowAnySHA1InWant', 'true');
  executable(root, ENGINE_NAME, ENGINE);
  writeFiles(root, { 'core/cli.mts': GATE });
  return {
    root,
    url: `file://${repo}`,
    commit: (files) => {
      writeFiles(repo, files);
      git('add', '--all');
      git('commit', '--quiet', '--allow-empty', '--message', 'change');
      return git('rev-parse', 'HEAD');
    },
    setup: (printed = []) => setupIn(root, printed),
    remove: () => {
      rmSync(root, { recursive: true, force: true });
    },
  };
}
