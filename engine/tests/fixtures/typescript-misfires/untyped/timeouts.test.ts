import { beforeEach } from 'vitest';

function before(source: string, anchor: string, text: string) {
  return source;
}
before(code, 'a', 'b');
const after = (source: string, text: string) => source + text;
after(code, 'b');
beforeEach(async () => setup(), 60_000);
beforeAll(async () => setup(), 60_000);
