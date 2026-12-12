const failAfter = (ms) => new Promise((resolve) => setTimeout(resolve, ms)).then(() => Promise.reject(new Error("t")));
export const run = () => Promise.race([sendPayment(), failAfter(10)]);