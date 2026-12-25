export interface Row {
  id: string;
  rank: number;
  open: boolean;
  owner?: Owner;
  tags: string[];
  cells: Cell[];
}
export interface Owner {
  id: string;
  name: string;
}
export interface Cell {
  key: string;
  text: string;
}
export class Task {
  id = '';
  done = false;
  private hits = 0;
  get visits(): number {
    this.hits += 1;
    return this.hits;
  }
  isLate(): boolean {
    this.hits += 1;
    return this.hits > 3;
  }
}
export type Shape = { kind: 'circle'; radius: number } | { kind: 'square'; side: number };
export type Handler = (value: string) => void;
export declare function isKnown(id: string): boolean;
export declare function report(id: string): void;
