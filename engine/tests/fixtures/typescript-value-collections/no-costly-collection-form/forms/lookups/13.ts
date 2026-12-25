export function sections(shelves: Shelf[], books: Book[]) {
  return shelves.map((shelf) => books.filter((b) => b.room === shelf.room && b.row === shelf.row));
}