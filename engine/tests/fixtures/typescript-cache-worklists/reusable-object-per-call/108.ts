import * as zod from 'zod';
const line = zod.object({ sku: zod.string() });
export function read(body: unknown) {
  return zod.object({ lines: zod.array(line) }).parse(body);
}
