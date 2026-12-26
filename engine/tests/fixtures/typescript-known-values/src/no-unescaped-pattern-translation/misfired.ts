export function allow(value: string) { return new RegExp(`^${value.replace(/\*\*/g, '.*').replace(/\*/g, '[^/]*')}$`); }
