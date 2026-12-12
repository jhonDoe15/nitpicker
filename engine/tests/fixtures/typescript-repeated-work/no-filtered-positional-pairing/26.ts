export function f(params: Type[], wanted: Type[]) { const declared = params.map(substitute).filter((kind) => !kind.isVariable); return declared.map((d, i) => unify(wanted[i]!, d)); }
declare function substitute(t: Type): Type;
declare function unify(a: Type, b: Type): void;