const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));
export const run = () => Promise.race([sendPayment().then((r) => r.id), rejectAfter(10)]);