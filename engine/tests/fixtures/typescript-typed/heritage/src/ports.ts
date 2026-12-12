export namespace Ports { export interface Clock { now(): number } }
export interface Store { get(id: string): string }
export interface CachedStore extends Store, Ports.Clock { clear(): void }
export class Base { protected log(text: string): void { console.log(text); } }
