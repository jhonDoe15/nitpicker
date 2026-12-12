import { Base, type CachedStore, type Store, Ports } from './ports';
export class MemoryStore extends Base implements CachedStore, Ports.Clock {
  private items = new Map<string, string>();
  get(id: string): string { this.log(id); return this.items.get(id) ?? ''; }
  clear(): void { this.items.clear(); }
  now(): number { return Date.now(); }
}
export function make(): Store { return new MemoryStore(); }
