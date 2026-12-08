const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));
export const run = (request) => Promise.race([charge(request), rejectAfter(10)]);