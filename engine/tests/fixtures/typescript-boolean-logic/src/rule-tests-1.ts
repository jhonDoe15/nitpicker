function f(a, b) { if (a < b) { return true; } return false; }
function f(a, b) { if (a < b) { return false; } else { return true; } }
function f(a) { if (a) { return false; } return true; }
function f(a, b) { if (a) { if (b) { run(); } } }
function f(a, b, c) { if (a) { if (b || c) { if (c) { run(); } } } }
function f(a) { if (!a) { run(); } else { stop(); } }
function f(a, b) { if (!a && !b) { run(); } else { stop(); } }
function f(a, b) { return !(a === b); }
function f(a, b) { const same = !(a == b); return same; }
function f(a, b) { return !a && !b; }
function f(a, b, c) { return !a || !b || !c; }
function f(a, b) { return (a < b) ? true : false; }
function f(a, b) { return (a < b) ? false : true; }
function f(a, b, c) { return a ? false : b < c; }
function f(a, b, c) { return a ? b < c : true; }
function f(a, b) { return !(a.find((x) => x) == b); }
