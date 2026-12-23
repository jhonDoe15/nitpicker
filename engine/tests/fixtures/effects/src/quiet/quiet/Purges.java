package quiet;

import java.util.List;
import org.springframework.stereotype.Service;

/** Deleting what was read does the same thing when two callers run it; anything written beside it does not. */
@Service
public class Purges {
    private final NoteRepository notes;

    public Purges(NoteRepository notes) {
        this.notes = notes;
    }

    public void purgeAll() {
        List<Note> stale = notes.findAll();
        if (!stale.isEmpty()) {
            notes.deleteAll(stale);
        }
    }

    public void purgeOne(long id) {
        Note found = notes.findById(id);
        if (found != null) {
            notes.delete(found);
        }
    }

    public void replaceOne(long id) {
        Note found = notes.findById(id);
        if (found != null) {
            notes.delete(found);
            notes.save(new Note());
        }
    }

    public void createOne(long id) {
        if (notes.findById(id) == null) {
            notes.save(new Note());
        }
    }
}
