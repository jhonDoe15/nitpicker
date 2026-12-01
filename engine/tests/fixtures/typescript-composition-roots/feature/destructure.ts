const { env, exit: leave } = process;
const { env: renamed = {} } = process;
const { ['env']: computed } = process;
const { env: { HOME } } = process;
const { argv, ...rest } = process;
const { exit: neverRead } = process;

export const a = env.A;
export const b = renamed;
export const c = computed;
export const d = HOME;
export const e = rest.env;
export const f = rest.argv;
export const g = rest['exit'];
export const h = (rest as unknown as { env: string }).env;
export const i = argv;
export function stopNow(): void {
  leave(1);
}
