import { readFileSync } from 'node:fs';
import path from 'node:path';

export function f(name: string) {
  readFileSync(path.join('/srv', name.replaceAll('.', '/')));
  readFileSync(path.join('/srv', `${name.replace(/\./g, '_')}.java`));
  readFileSync('/srv/' + name.replaceAll('.', ''));
  readFileSync(path.join('/srv', name.replace('.', '/')));
  readFileSync(path.join('/srv', name.replace(/\./, '/')));
  readFileSync(path.join('/srv', name.replaceAll('.', '.')));
  readFileSync(path.join('/srv', name.replaceAll('.', '$&')));
  readFileSync(path.join('/srv', name.replaceAll('.', '/').replaceAll('/', '.')));
  readFileSync(path.resolve('/srv', name.replaceAll('.', '/')));
  const file = `${name.replaceAll('.', '/')}.java`;
  readFileSync(path.join('/srv', file));
  readFileSync(path.join('/srv', name.replace(/\./gy, ''), 'x'));
  readFileSync(path.join('/srv', `.${name.replaceAll('.', '')}.`, 'x'));
  readFileSync(path.join('/srv', '.' + name.replaceAll('.', '') + '.'));
  readFileSync(path.join('/srv', '.' + name.replaceAll('.', '')));
}
