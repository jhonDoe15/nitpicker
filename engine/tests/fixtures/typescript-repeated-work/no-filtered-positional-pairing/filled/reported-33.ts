export function same(rows: Row[], page: Page, others: Row[]) { const kept = rows.filter((row) => row.ok); return kept.length === others.length && kept.every((row, at) => row === page.rows[at]); }
