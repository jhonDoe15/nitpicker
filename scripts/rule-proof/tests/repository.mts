import { execFileSync } from 'node:child_process';
import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import type { Setup } from '../proof.mts';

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
  process.exit(2);
}
const rules = args.includes('--rules') ? after('--rules').split(',') : known;
const findings = [];
const handBacks = [];
for (const file of fs.readFileSync(after('--files'), 'utf8').split('\\n').filter(Boolean)) {
  const [read] = file.split('\\t');
  if (!/\\.(java|rs|ts|sql)$/.test(read)) continue;
  fs.readFileSync(read, 'utf8').split('\\n').forEach((text, index) => {
    if (text.includes('UNREADABLE')) handBacks.push({ file, reason: 'no-types' });
    for (const rule of rules) {
      if (text.includes(rule.toUpperCase())) {
        findings.push({ file: read, rule, line: index + 1, column: 1, message: rule + ' here' });
      }
    }
  });
}
fs.writeFileSync(after('--out'), JSON.stringify({ findings, handBacks }));
`;

export type Repository = {
  readonly root: string;
  readonly url: string;
  readonly commit: (files: Readonly<Record<string, string | undefined>>) => string;
  readonly setup: (printed?: string[]) => Setup;
  readonly remove: () => void;
};

export function repository(): Repository {
  const root = mkdtempSync(path.join(tmpdir(), 'rule-proof-test-'));
  const repo = path.join(root, 'repo');
  mkdirSync(repo);
  const git = (...args: string[]): string => {
    const identity = ['-c', 'user.name=test', '-c', 'user.email=test@example.invalid'];
    return execFileSync('git', ['-C', repo, ...identity, ...args], { encoding: 'utf8' }).trim();
  };
  git('init', '--quiet');
  git('config', 'uploadpack.allowFilter', 'true');
  git('config', 'uploadpack.allowAnySHA1InWant', 'true');
  writeFileSync(path.join(root, 'engine'), ENGINE);
  chmodSync(path.join(root, 'engine'), 0o755);
  return {
    root,
    url: `file://${repo}`,
    commit: (files) => {
      for (const [file, text] of Object.entries(files)) {
        const target = path.join(repo, file);
        mkdirSync(path.dirname(target), { recursive: true });
        if (text === undefined) {
          rmSync(target);
        } else {
          writeFileSync(target, text);
        }
      }
      git('add', '--all');
      git('commit', '--quiet', '--allow-empty', '--message', 'change');
      return git('rev-parse', 'HEAD');
    },
    setup: (printed = []) => ({
      engine: { binary: path.join(root, 'engine'), xpathRules: 'unused', root },
      cache: path.join(root, 'cache'),
      print: (text) => printed.push(text),
    }),
    remove: () => {
      rmSync(root, { recursive: true, force: true });
    },
  };
}
