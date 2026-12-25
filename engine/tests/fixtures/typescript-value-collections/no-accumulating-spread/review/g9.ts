export function hook(name: string, h: Hook, st: St) { h.keys.forEach((k) => { check(k); st.hooks = { ...st.hooks, [name]: h }; }); }
