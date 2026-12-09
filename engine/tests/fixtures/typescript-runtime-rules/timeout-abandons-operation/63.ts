const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));
export const run = (params) => Promise.race([charge(params), rejectAfter(10)]);