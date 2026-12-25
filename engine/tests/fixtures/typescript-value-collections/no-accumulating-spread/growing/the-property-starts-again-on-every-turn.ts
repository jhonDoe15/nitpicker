export function pages(view: View, pages: Page[]) {
  for (const page of pages) {
    view.rows = [];
    view.rows = [...view.rows, page.first];
  }
}
