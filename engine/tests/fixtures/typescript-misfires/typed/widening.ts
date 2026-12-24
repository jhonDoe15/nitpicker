type Row = { readonly severity: 'error' | 'warn' };
declare function cruise(set: { rows: Row[] }): void;
declare function log(value: object): void;

export function needed() {
  const set: object = { rows: [{ severity: 'error' }] };
  cruise(set);
}

export function passed(port: number) {
  const config: object = { port };
  log(config);
}

export function aliased(key: string, given?: Record<string, string>) {
  const HOSTS: Record<string, string> = { a: 'a' };
  const hosts = given ?? HOSTS;
  return hosts[key];
}

export function renamed() {
  const HOSTS: Record<string, string> = { a: 'a' };
  const hosts = HOSTS;
  return hosts.a;
}

declare function consume(table: Record<string, Row>): void;

export function neededTable() {
  const rows: Record<string, Row> = { first: { severity: 'error' } };
  consume(rows);
}
