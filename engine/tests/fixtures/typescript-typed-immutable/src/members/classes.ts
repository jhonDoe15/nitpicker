export class Account {
  public balance: number = 0;
  readonly owner: string;
  private secret = 'x';
  #hidden = 1;
  static count: number[] = [];
  readonly items: number[] = [];
  constructor(owner: string, public readonly tags: string[], private notes: readonly string[], readonly ok: readonly number[]) { this.owner = owner; void this.secret; void this.#hidden; }
  get total(): number[] { return this.items; }
  set total(value: number[]) { void value; }
  deposit(amount: number, into: { sum: number }): Account { void amount; void into; return this; }
  static make(): Account { return new Account('', [], [], []); }
  method() { return { a: 1 }; }
  arrow = (value: number[]) => value;
}
export interface Shape { readonly area: () => number; readonly name: string; perimeter(): number }
export function useShape(shape: Shape, list: readonly Shape[]): void { void [shape, list]; }
export function useClass(account: Account, ro: Readonly<Account>): void { void [account, ro]; }
