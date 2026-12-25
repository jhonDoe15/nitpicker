export const top = (all: number[]) => all.slice(0, 5).map((x) => x.toLocaleString('en', { style: 'percent' }));
