interface J {[k:string]:number; a:number}; declare const o:J; export function f(w:string){ if (w==='a' && o.a>1) { o.zz; return o.a>0 ? 1:2 } return 0 }
