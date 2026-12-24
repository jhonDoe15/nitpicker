import { execFileSync, spawnSync } from 'node:child_process';

execFileSync('git', ['status'], { env: { ...process.env, GIT_DIR: directory, HOME: home } });
execFileSync('git', ['status'], { env: { HOME: home, ...process.env } });
execFileSync('git', ['status'], { env: { ...process.env, ...extra, ...process.env, GIT_CONFIG_NOSYSTEM: '1' } });
execFileSync('git', ['status'], { env: { ...process.env, /* kept */ HOME: home, } });
spawnSync('git', ['status'], { env: { ...(process.env), PATH: path } });
spawnSync('git', ['status'], { env: { ...base, PATH: path } });
