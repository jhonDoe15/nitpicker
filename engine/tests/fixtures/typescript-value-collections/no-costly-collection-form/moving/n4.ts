export function f(xs: X[], us: U[]) { for (const x of xs) { try { return us.find((u) => u.id === x.id)!.name; } catch { continue; } } }
