export function f(mods: Mod[]) { mods.forEach((mod) => { const same = mods.filter((m) => m.name === mod.name); if (same.length > 1) mod.name = dash(mod.name); }); }
