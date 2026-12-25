function f0(list: User[], id: string) { f1(list, id); f1(list, id); }
function f1(list: User[], id: string) { f2(list, id); f2(list, id); }
function f2(list: User[], id: string) { f3(list, id); f3(list, id); }
function f3(list: User[], id: string) { f4(list, id); f4(list, id); }
function f4(list: User[], id: string) { f5(list, id); f5(list, id); }
function f5(list: User[], id: string) { f6(list, id); f6(list, id); }
function f6(list: User[], id: string) { f7(list, id); f7(list, id); }
function f7(list: User[], id: string) { f8(list, id); f8(list, id); }
function f8(list: User[], id: string) { f9(list, id); f9(list, id); }
function f9(list: User[], id: string) { f10(list, id); f10(list, id); }
function f10(list: User[], id: string) { f11(list, id); f11(list, id); }
function f11(list: User[], id: string) { f12(list, id); f12(list, id); }
function f12(list: User[], id: string) { f13(list, id); f13(list, id); }
function f13(list: User[], id: string) { f14(list, id); f14(list, id); }
function f14(list: User[], id: string) { f15(list, id); f15(list, id); }
function f15(list: User[], id: string) { f16(list, id); f16(list, id); }
function f16(list: User[], id: string) { f17(list, id); f17(list, id); }
function f17(list: User[], id: string) { f18(list, id); f18(list, id); }
function f18(list: User[], id: string) { f19(list, id); f19(list, id); }
function f19(list: User[], id: string) { f20(list, id); f20(list, id); }
function f20(list: User[], id: string) { return new Set(list).has(id); }
export function all(users: User[], ids: string[]) { for (const id of ids) { f0(users, id); } }
