import assert from 'node:assert';

it('narrows before reading', () => {
  const symbol = checker.getSymbolAtLocation(node);
  assert.ok(symbol);
  assert.strictEqual(symbol.name, 'x');
  const handler = handlers.get('click');
  assert(handler);
  handler('event');
  assert.ok(result.value);
  use(result.value);
});

it('checks truthiness only', () => {
  const count = total();
  assert.ok(count);
  use(other);
  assert.ok(!flag);
  flag.reset();
});
