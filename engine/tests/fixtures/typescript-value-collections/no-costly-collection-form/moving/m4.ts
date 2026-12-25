export function f(zones: Z[]) { zones.forEach((z, index) => { const first = zones.findIndex((o) => o.id === z.id); if (first !== index) warn(z); }); }
