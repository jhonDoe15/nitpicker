package quiet;

import java.util.List;

/** A lazy relation read once, for the one shelf a loop looks for, next to one read for every shelf. */
public class Shelves {
    private final ShelfRepository shelves;

    public Shelves(ShelfRepository shelves) {
        this.shelves = shelves;
    }

    public int notesOfOne(long id) {
        for (Shelf shelf : shelves.findAll()) {
            if (shelf.id == id) {
                return shelf.getNotes().size();
            }
        }
        return 0;
    }

    public int notesOfAll() {
        int total = 0;
        for (Shelf shelf : shelves.findAll()) {
            total += shelf.getNotes().size();
        }
        return total;
    }
}
