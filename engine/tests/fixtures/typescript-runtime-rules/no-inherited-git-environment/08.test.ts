import { execFileSync } from 'node:child_process';
scrubGitEnvironment();
execFileSync('git', ['init'], { cwd: dir });
