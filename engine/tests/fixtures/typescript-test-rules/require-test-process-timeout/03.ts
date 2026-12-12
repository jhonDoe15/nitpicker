import * as cp from 'node:child_process';
import { spawnSync } from 'node:child_process';

cp['spawnSync']('tool', { timeout: 0 });
spawnSync('tool', [], { timeout: 1000 });
spawnSync('tool', [], { timeout: Number(process.env.WAIT) });
cp.execSync('tool', OPTIONS);
cp.spawn('tool');
