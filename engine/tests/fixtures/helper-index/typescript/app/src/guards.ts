export const isUser = (value: unknown): value is User => typeof value === 'object';
export const isOrder = (value: unknown): value is Order => typeof value === 'object';
export function minus(a: number, b: number) { return a - b; }
export function reversed(b: number, a: number) { return a - b; }
