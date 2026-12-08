const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));
export const run = () => Promise.race([Promise.all([charge(), notify()]), rejectAfter(10)]);