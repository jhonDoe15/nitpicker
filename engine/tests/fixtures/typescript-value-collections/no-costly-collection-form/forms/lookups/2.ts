export function menu(data: Menu) {
  for (const category of data.categories) {
    show(category.title, data.products.filter((product) => product.categoryId === category.id));
  }
}