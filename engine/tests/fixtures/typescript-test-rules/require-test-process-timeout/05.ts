import { spawnSync } from 'node:child_process';

const a = { x: undefined };
const b = [undefined];
spawnSync('tool', ['a'], undefined);
const c = undefined;
spawnSync('tool', ['a'], c);
