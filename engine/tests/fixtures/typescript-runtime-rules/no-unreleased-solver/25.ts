function f(f) {
  for (;;) {
    f();
  }
  const solver = new z3.Solver();
  solver.check();
}

function g() {
  let g;
  const solver = new z3.Solver();
  solver.check();
}
for (;;) g();
