import { execFileSync, execSync } from 'node:child_process';
import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
const dir = mkdtempSync(tmpdir());
execFileSync('git', ['init'], { cwd: dir });
execSync('git add a && git commit -m initial', { cwd: dir });
execFileSync('git', ['-C', dir, 'add', 'a']);
execFileSync('git', ['config', 'user.name', 'a'], { cwd: dir, env: { ...process.env } });
