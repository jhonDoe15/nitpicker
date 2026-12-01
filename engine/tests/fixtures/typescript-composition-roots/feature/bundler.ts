export const mode = process.env.NODE_ENV;
export const pub = process.env.NEXT_PUBLIC_API;
export const secret = process.env.API_KEY;
export const meta = import.meta.env.MODE;
export const whole = process.env;
export const wrapped = (process.env as Record<string, string>).NODE_ENV;
