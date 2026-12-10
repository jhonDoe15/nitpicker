function f(a, b) { return x && !a && !b; }
function f(a, b) { return !a ?? b; }
function f(a) { if (!!a) { run(); } }
function f(a) { return !!a; }
function f(a, b) { return a ? b : false; }
function f(a, b) { return a ? false : b; }
function f(a) { return a === undefined ? [a] : true; }
function f(a, b) { while (a !== b) { step(); } }
function f(a, b, c) { return !a ? (b ? 1 : 2) : c; }
function f(a) { return !((a as any).b == 1); }
function f(a) { return !(a!.b == 1); }
function f(a) { return !(a.g<number>() == 1); }
function f(a, b) { return !(a satisfies boolean) && !b; }
