function f(requestHeaders) { const allowedHeaderNames = new Set(requestHeaders); return allowedHeaderNames.has(requestHeaders.name.toLowerCase()); }
