export function a() { try { run(); } catch (error) { logger.error(new ParseError(error)); } }
export function b() { try { run(); } catch (error) { const wrapped = new ParseError(error as Error); logger.error(wrapped); } }
export function c() { try { run(); } catch (error) { return new ParseError(error); } }
export function d() { try { run(); } catch (error) { failures.enqueue(new ParseError(error)); } }
