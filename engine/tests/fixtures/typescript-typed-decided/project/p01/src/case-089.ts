declare const user: { active: boolean } | undefined; declare function load(): void;
export function f() { if (user === undefined) return; if (user !== undefined && user.active) load(); }
