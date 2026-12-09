function f() { const a = JSON.sort()[0]; return a; }
function f2() { const a = Promise.sort()[0]; return a; }
function f3() { const a = Array.sort()[0]; return a; }
function f4() { const a = window.sort()[0]; return a; }
function f5() { const a = undefined.sort()[0]; return a; }
function f6() { const a = arguments.sort()[0]; return a; }
function f7() { const a = globalThis.sort()[0]; return a; }
function g() { const xs = [3]; const a = xs.sort()[0]; return a; }
function h1() { const a = arguments.sort()[0]; arguments.x; return a; }
function h2() { arguments.x; const a = arguments.sort()[0]; return () => arguments; }
function h3() { const a = arguments.sort()[0]; return function () { return arguments; }; }
const h4 = () => { const a = arguments.sort()[0]; return a; };
