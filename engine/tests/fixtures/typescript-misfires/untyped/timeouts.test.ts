import { beforeAll as hook } from 'vitest';
import { after as append } from './support';

function before(source: string, anchor: string, text: string) {
  return source;
}
before(code, 'a', 'b');
const after = (source: string, text: string) => source + text;
after(code, 'b');
beforeEach(async () => setup(), 60_000);
beforeAll(async () => setup(), 60_000);
function beforeEach(run: () => void, ms?: number) {
  hook(run, ms);
}
beforeEach(() => {}, 120_000);
append(code, 'b');
