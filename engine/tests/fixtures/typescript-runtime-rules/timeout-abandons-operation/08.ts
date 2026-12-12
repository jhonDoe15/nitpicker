const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));
export const run = (extra) => Promise.race([sendPayment({ ...extra }), rejectAfter(10)]);