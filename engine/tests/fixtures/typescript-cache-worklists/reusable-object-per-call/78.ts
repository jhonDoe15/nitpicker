export const show = (all: number[]) => all.map((x) => x.toLocaleString('en', { 'style': 'percent' }));
