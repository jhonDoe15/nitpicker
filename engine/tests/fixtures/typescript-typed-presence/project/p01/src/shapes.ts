export interface Shape { name?: string; flag?: boolean; code?: string; kind?: "" | "x"; hex?: string; dec?: string; exp?: string; neg?: string; big?: string; tpl?: string; quoted?: string; computed?: string; nested?: { inner?: string }; listed?: string; passed?: string; element?: string; compound?: string; untouched?: string; viaClass?: string }
export class Holder { own?: string; kept?: string = ""; constructor(public title?: string, readonly count?: string) {} clear() { this.own = ""; } }
export enum Level { None = "", High = "high" }
export function take(first?: string, second?: boolean, ...rest: string[]) { return [first, second, rest]; }
export function over(value: string): void;
export function over(value: string, other?: string): void;
export function over(value: string, other?: string) { return [value, other]; }
