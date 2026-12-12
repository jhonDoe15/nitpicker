import { execFileSync, execSync, spawnSync } from 'node:child_process';

spawnSync('tool');
spawnSync('tool', ['--flag']);
spawnSync('tool', ['--flag'], { cwd: '.' });
execSync('tool');
execSync('tool', { cwd: '.' });
execFileSync('tool', ['--flag'], { timeout: 0 });
