import { execFileSync, execSync } from 'node:child_process';
import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
const dir = mkdtempSync(tmpdir());
const git = (...args: string[]) => execFileSync('git', args, { cwd: dir });
execSync(`git commit -m ${message}`, { cwd: dir });
