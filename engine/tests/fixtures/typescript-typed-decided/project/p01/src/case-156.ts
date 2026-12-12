interface J {[k:string]:number}; declare const j:J; export function f(){ return j.zz === 1 && j.zz === 2 ? 1 : 2 }
