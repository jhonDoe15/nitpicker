import fs from 'node:fs';
export function f(dir: string) {
      for (const name of fs.readdirSync(dir, 'utf8')) {
      if (fs.statSync(dir + '/' + name).isDirectory()) use(name); }
      }
declare function use(n: string): void;