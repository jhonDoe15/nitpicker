const a=(n:number|undefined)=>n!==undefined&&n>0; export function f(x:number){ if (a(x)) { return x>0 ? 1:2 } return 0 }
