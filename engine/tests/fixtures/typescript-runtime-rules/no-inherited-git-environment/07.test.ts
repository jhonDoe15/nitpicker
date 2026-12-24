import { execFileSync } from 'node:child_process';
function unsetGitEnvIsReported() {}
execFileSync('git', ['init', '--bare', dir]);
execFileSync('git', ['init', '--bare'], { cwd: dir });
execFileSync('git', ['--git-dir', other, 'tag', 'v1'], { cwd: dir });
execFileSync('git', ['--git-dir', other, 'commit'], { cwd: dir });
execFileSync('git', ['-C', '.', 'add', 'a']);
execFileSync('git', ['clean', '-dn'], { cwd: dir });
execFileSync('git', ['symbolic-ref', '-d', 'HEAD'], { cwd: dir });
execFileSync('git', ['replace', 'a', 'b'], { cwd: dir });
execFileSync('git', ['config', 'core.commentChar', '-'], { cwd: dir });
execFileSync('/usr/bin/git', ['init'], { cwd: dir });
execFileSync('git', ['remote', 'set-head', 'origin', '-a'], { cwd: dir });
execFileSync('git', ['worktree', 'prune', '-n'], { cwd: dir });
