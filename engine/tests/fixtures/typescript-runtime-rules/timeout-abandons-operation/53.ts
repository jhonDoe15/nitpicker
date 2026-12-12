const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));
async function charge(order, abort?: AbortSignal) { return order; }
export const run = (order) => Promise.race([charge(order), rejectAfter(10)]);