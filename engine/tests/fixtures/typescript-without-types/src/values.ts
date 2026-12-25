export const config: unknown = { port: 80 };
export const loaded: unknown = load();
export const empty: object = {};

export function hour(date: { getHours(): number }) {
  const now = new Date();
  return now.getHours() + date.getHours();
}

export class Stack {
  push(item: string) {
    this.items.push(item);
  }

  close() {
    this.pool.close();
  }

  rename(name: string) {
    this.owner.rename(name);
  }
}
