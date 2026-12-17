package quiet;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;

/**
 * A class named like a repository whose method only scans memory, next to ones that query, read files, or that a
 * subclass replaces with a query.
 */
public class SiteRepository {
    private final NoteRepository notes;

    public SiteRepository(NoteRepository notes) {
        this.notes = notes;
    }

    public boolean eligible(List<String> interfaces, String id) {
        return interfaces.stream().anyMatch(id::equals);
    }

    public boolean onDisk(String name) {
        return Files.exists(Path.of(name));
    }

    public boolean known(long id) {
        return id > 0;
    }

    public boolean stored(long id) {
        return notes.findById(id) != null;
    }
}
