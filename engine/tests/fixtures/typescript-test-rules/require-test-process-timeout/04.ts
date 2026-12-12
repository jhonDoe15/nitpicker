import { execSync } from 'node:child_process';

const OPTIONS = {};
OPTIONS.timeout = 1000;
execSync('tool', OPTIONS);
execSync('tool', { timeout: 1000 });
const execFileSync = (command) => command;
execFileSync('tool');
