import { container } from 'tsyringe';
export const run = ({ resolve }: typeof container) => resolve('a');
export function loop() { for (const { resolveAll } of [container]) { resolveAll('a'); } }
export function assign() { let resolve; for ({ resolve } of [container]) { void resolve; } }
