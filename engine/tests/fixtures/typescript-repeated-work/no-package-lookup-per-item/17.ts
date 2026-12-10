function g(g) {
  for (const item of items) {
    g(item);
  }
  return require.resolve('x');
}

function h() {
  var h = 1;
  return require.resolve('y');
}
for (const item of items) h();
