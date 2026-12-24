import { execa } from 'execa';
import { temporaryDirectory } from 'tempy';
const cwd = temporaryDirectory();
await execa('git', ['init'], { cwd });
await execa('git', ['tag', 'v1'], { cwd, env: { LANG: 'C' } });
await execa('git', ['tag', 'v2'], { cwd, env, extendEnv: false });
