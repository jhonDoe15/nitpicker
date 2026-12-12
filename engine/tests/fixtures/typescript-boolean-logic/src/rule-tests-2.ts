function f(a, b, c) { return !a ? b : c; }
function f(a, b) { return !!(a < b); }
function f() { return !true; }
function f(a, b) { while (!(a == b)) { step(); } }
const x = (a, b) => !a && !b;
function f(a, b, c) { if (c) { if (!(a == b)) { run(); } } else { stop(); } }
for (const a of list) if (!a) { run(); } else { stop(); }
switch (k) { case 1: if (a) { if (b) { run(); } } }
namespace N { if (a) { if (b) { run(); } } }
function f(a, b, c) { return !!a ? b : c; }
function f(a) { if (!!a) { run(); } else { stop(); } }
function f(a, b, c) { return !!!a ? b : c; }
export function f(name: string) { if (name) { return true; } return false; }
export function f(count: number) { return count ? true : false; }
export function f(flag: boolean | undefined) { return !!flag; }
export function f(ready: boolean, b: string) { return ready ? b : false; }
