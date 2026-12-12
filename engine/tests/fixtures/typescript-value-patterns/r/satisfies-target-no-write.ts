declare const s: string; declare const o: any; declare function f(...a: any[]): any;
let re: any = /a/g; (re satisfies any) = /b/g; re.test(s); re.test(s);
