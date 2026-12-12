export function a() { try { return run(); } catch { return { kind: 'malformed-json' }; } }
export function b() { try { return run(); } catch (error) { return { ok: false, error }; } }
export function c() { try { return run(); } catch (error) { return {}; } }
export function d() { try { return run(); } catch { return {} as Result; } }
export function e() { try { return run(); } catch { return { ...base } as Result; } }
export function f() { try { return run(); } catch (error) { return toFailure(error); } }
export function g() { try { return run(); } catch (error) { return error; } }
export function h() { try { return run(); } catch (error) { return error.message; } }
export function i() { try { return run(); } catch (error) { return [error]; } }
export function j() { try { return run(); } catch (error) { return null; } }
