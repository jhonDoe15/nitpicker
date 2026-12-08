export function f(dir: string) { for (const name of readdirSync(dir)) {
  if (statSync(dir + name).isDirectory()) use(name); } }
declare function readdirSync(d: string): string[];
declare function statSync(p: string): { isDirectory(): boolean };
declare function use(n: string): void;