const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));
export const run = (ctx) => Promise.race([charge(ctx), rejectAfter(10)]);