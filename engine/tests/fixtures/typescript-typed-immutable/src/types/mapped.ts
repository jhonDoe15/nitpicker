type Mutable<T> = { -readonly [K in keyof T]: T[K] };
type Frozen<T> = { readonly [K in keyof T]: T[K] };
type Rec = Record<string, number>;
type ReadRec = Readonly<Record<string, number>>;
export function m1(a: Mutable<{ readonly x: number }>, b: Frozen<{ x: number }>, c: Rec, d: ReadRec): void { void [a, b, c, d]; }
export function m2(a: Partial<{ readonly x: number }>, b: Required<{ readonly x?: number }>, c: Pick<{ readonly x: number; y: string }, 'x'>): void { void [a, b, c]; }
export function m3(a: Omit<{ readonly x: number; y: string }, 'y'>, b: Readonly<Partial<{ x: number[] }>>): void { void [a, b]; }
export function m4<T>(a: T, b: Readonly<T>, c: readonly T[]): T { void [b, c]; return a; }
export function m5<T extends object>(a: T, b: Readonly<T>): void { void [a, b]; }
export function m6(a: { readonly [key: string]: number }, b: { [key: string]: number }, c: { readonly [key: number]: string[] }): void { void [a, b, c]; }
export function m7(a: ReadonlyArray<readonly number[]>, b: ReadonlyArray<number[]>, c: readonly [number, string], d: [number, string]): void { void [a, b, c, d]; }
export function m8(a: readonly [readonly number[], string], b: readonly [...number[]], c: readonly [x: number, y?: string]): void { void [a, b, c]; }
