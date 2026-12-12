function add(key, value) { Math.set(key, value); return () => Math.delete(key); }
