export function wire(xs: X[], save: Save) { let list: P[] = []; for (const x of xs) x.on('change', (p: P) => { list = [...list, p]; save(list); }); }
