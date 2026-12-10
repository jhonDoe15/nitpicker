export function a() { try { run(); } catch (error) { void error; } }
export function b() { try { run(); } catch (error) { String(error); } }
export function c() { try { run(); } catch (error) { `${error}`; } }
export function d() { try { run(); } catch (error) { `${error.message}`; } }
