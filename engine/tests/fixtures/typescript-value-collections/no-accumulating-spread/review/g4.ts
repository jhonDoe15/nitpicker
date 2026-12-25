export const rows = (xs: X[], save: Save) => { let data = {}; return xs.map((x) => ({ onChange: (part: P) => { data = { ...data, ...part }; save(data); } })); };
