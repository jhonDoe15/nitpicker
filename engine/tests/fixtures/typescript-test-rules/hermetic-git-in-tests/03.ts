import { execFileSync } from 'node:child_process';
const GLOBAL = 'GIT_CONFIG_GLOBAL';
execFileSync('git', [], { env: { [GLOBAL]: 'x', GIT_CONFIG_NOSYSTEM: '1' } });
execFileSync('git', [], { env: { GIT_CONFIG_GLOBAL: 'x', GIT_CONFIG_NOSYSTEM: '1' }, });
execFileSync('git', [], {
  cwd: 'x',
  env: {
    PATH: 'p',
  },
});
execFileSync('git', [], {
  cwd: 'x',
  env: {
    PATH: 'p'
  },
});
execFileSync('git', [], { env: { PATH: 'p', ...process.env } });
execFileSync('git', [], { env: { ...process.env, PATH: 'p', GIT_CONFIG_GLOBAL: 1 } });
execFileSync('git', [], { env: { 1: 2 } });
execFileSync('git', [], { 'env': { A: 1 } });
execFileSync('git', [], { env: { A: 1 }, env: { B: 1 } });
execFileSync('git', [], { env: undefined });
execFileSync('git', [], { env: null });
execFileSync('git', [], { env: { /* c */ A: 1 } });
execFileSync('git', [], {});
execFileSync('git', [], { /* c */ });
execFileSync('git', [], {
});
execFileSync('git', ['-C', 'x', 'init']);
execFileSync('git', ['-c', 'a=b', 'status']);
execFileSync('git', [...rest]);
execFileSync('git', ...rest);
execFileSync(...rest);
execFileSync('git',);
execFileSync('git', [], {} /* c */);
execFileSync('git', [], { env: { A: 1 } as any });
execFileSync('git', [], { env: { A: 1 } satisfies object });
execFileSync('git', [], { env: <any>{ A: 1 } });
execFileSync('git', [], { env: { GIT_CONFIG_GLOBAL: 1 }, shell: true });
