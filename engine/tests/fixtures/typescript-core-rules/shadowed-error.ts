class Error {}
export function f() { try { a(); } catch (e) { throw new Error("x"); } }
export function g(TypeError: any) { try { a(); } catch (e) { throw new TypeError("x"); } }
