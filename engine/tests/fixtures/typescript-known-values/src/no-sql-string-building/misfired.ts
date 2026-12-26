declare const pool: { query(text: string): unknown };
export const page = (limit: number) => pool.query(`SELECT * FROM users LIMIT ${limit}`);
