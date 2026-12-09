const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));
export const run = (a, b) => Promise.race([charge(a), charge(b), rejectAfter(10)]);