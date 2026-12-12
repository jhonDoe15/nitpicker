const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));
export const run = (cancelReason) => Promise.race([charge(cancelReason), rejectAfter(10)]);