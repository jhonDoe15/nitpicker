import { execFileSync, execSync } from 'node:child_process';
import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
const dir = mkdtempSync(tmpdir());
delete process.env.GIT_DIR;
execFileSync('git', ['init'], { cwd: dir });
