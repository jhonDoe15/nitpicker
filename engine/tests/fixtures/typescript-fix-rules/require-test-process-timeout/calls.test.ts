import { execFileSync, execSync, spawnSync } from 'node:child_process';

spawnSync('tool');
spawnSync('tool', ['--flag']);
spawnSync('tool', ['--flag'], { cwd: '.' });
spawnSync('tool', ['--flag'], {});
spawnSync('tool', [], {/* prettier-ignore */});
spawnSync('tool', undefined, { cwd: '.' });
spawnSync('tool', { cwd: '.' });
spawnSync('tool', ['--flag'], options);
spawnSync(...args);
execSync('tool');
execSync('tool', { cwd: '.' });
execSync('tool', { timeout: 0, cwd: '.' });
execSync('tool', options);
execFileSync('tool', ['--flag'], { stdio: 'pipe', });
