import { execFileSync, spawnSync } from 'node:child_process';

const a = { x: undefined };
configure(undefined);
spawnSync('tool', ['a'], undefined);
const c = undefined;
execFileSync('tool', ['a'], c);
