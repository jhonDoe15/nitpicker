declare const s: string; declare const o: any; declare function f(...a: any[]): any;
let re: any = /a/g; (re as any as any) = 1; re.test(s); re.test(s);
