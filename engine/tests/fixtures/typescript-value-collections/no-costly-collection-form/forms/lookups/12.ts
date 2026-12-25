export function stocked(lines: Line[], products: Product[]) {
  return lines.map((line) =>
    products.find((item) => item.sku === line.sku && line.store === item.stock.store),
  );
}