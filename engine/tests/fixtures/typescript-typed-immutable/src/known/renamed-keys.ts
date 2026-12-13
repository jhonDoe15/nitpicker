type Prefixed<T> = { [K in keyof T as `x_${K & string}`]: T[K] };
export function b(x: Prefixed<{ readonly a: number }>) {}
