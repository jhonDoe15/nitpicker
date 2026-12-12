const cp = require('node:child_process');
const { execFileSync: run } = require('child_process');

cp.execSync('tool', { timeout: undefined });
run('tool', undefined, { timeout: -1 });
cp.spawnSync('tool', [], { ...base, cwd: '/tmp' });
