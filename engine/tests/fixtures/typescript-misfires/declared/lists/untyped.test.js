export function lists(items) {
  let kept = items.map(String);
  const fixed = items.map(String);
  expect(kept).toContain('a');
  expect(fixed).toContain('a');
}

export function setAnew(items) {
  let out = [];
  out = render(items);
  expect(out).toContain('a');
}
