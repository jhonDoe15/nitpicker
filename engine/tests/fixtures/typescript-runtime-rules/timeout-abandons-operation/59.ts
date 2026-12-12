const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));
export const run = (req) => Promise.race([charge(req), rejectAfter(10)]);