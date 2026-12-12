const { execFileSync, spawnSync } = require('child_process');
const cp = require('node:child_process');
const { execa } = require('execa');
execFileSync('git', ['init']);
cp.execFileSync('git', ['init'], { cwd: 1 });
spawnSync('git', ['init'], { env: { A: 1 } });
execa('git', ['init']);
const { x } = require('child_process');
x('git');
