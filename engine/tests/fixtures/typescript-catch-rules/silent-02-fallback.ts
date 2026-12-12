export function a() { try { run(); } catch { useFallback(); } }
export function b() { try { return load(); } catch { return undefined; } }
export function c() { try { return load(); } catch (error) { useFallback(); } }
