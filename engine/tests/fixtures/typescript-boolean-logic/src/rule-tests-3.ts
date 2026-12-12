export function f(ready: boolean) { if (ready) { return true; } return false; }
export function f(ready: boolean) { return ready ? true : false; }
export function f(ready: boolean) { return !!ready; }
export function f(ready: boolean, b: boolean) { return ready ? b : false; }
export function f(items: string[]) { return items.includes("a") ? true : false; }
function f(a, b) { return a < b; }
function f(ready) { if (ready) { return true; } return false; }
function f(ready) { return ready ? true : false; }
function f(a, b) { if (a) { if (b) { run(); } else { stop(); } } }
function f(a, b) { if (a) { if (b) { run(); } } else { stop(); } }
function f(a, b) { if (a) { prepare(); if (b) { run(); } } }
function f(a, b) { if (!a) { run(); } else if (b) { stop(); } }
function f(a) { if (!a) { run(); } }
function f(a, b, c) { return !a ? b : c ? 1 : 2; }
function f(a, b) { return !(a < b); }
function f(a, b, c) { return !a && !b && c; }
