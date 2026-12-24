package stale;

import jakarta.persistence.EntityManager;
import org.springframework.transaction.annotation.Propagation;
import org.springframework.transaction.annotation.Transactional;

public class Reader {
    private final NoteRepository notes;
    private final EntityManager entities;

    public Reader(NoteRepository notes, EntityManager entities) {
        this.notes = notes;
        this.entities = entities;
    }

    @Transactional
    public Note joined(Long id) {
        return notes.findById(id).orElseThrow();
    }

    @Transactional(propagation = Propagation.REQUIRES_NEW)
    public Note apart(Long id) {
        return notes.findById(id).orElseThrow();
    }

    public Note fresh(Long id) {
        entities.clear();
        return notes.findById(id).orElseThrow();
    }
}
