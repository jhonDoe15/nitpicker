declare const x: number[];
try {} catch ({a = (Array) => [...Array.from(x)]}) {}
try {} catch ({b = () => [...Array.from(x)]}) { const Array = 1; }
try {} catch ({c = function (Array) { return [...Array.from(x)]; }}) {}
try {} catch ({d = () => { const Array = { from: (v: number[]) => v }; return [...Array.from(x)]; }}) {}
try {} catch ({Array, a = () => { try {} catch ({b = () => [...Array.from(x)]}) { } }}) {}
try {} catch ({Array, a = () => { try {} catch ({b = [...Array.from(x)]}) { } }}) {}
try {} catch ({Array = 1, a = () => { try {} catch ({b = () => [...Array.from(x)]}) { } }}) {}
try {} catch ({Array, a = function () { try {} catch ({b = () => [...Array.from(x)]}) { } }}) {}
try {} catch ({Array, a = () => { try {} catch ({b = () => [...Array.from(x)]}) { var z } }}) {}
try {} catch ({a = () => { try {} catch ({b = () => [...Array.from(x)]}) { } }}) { const Array = 1; }
try {} catch ({a = () => { try {} catch ({b = () => [...Array.from(x)]}) { const Array = 1; } }}) {}
try {} catch ({a = () => { try {} catch (Array) { [...Array.from(x)] } }}) {}
export {};
