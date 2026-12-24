package stale;

import jakarta.persistence.EntityManager;
import java.util.Iterator;
import java.util.List;
import org.springframework.transaction.annotation.Propagation;
import org.springframework.transaction.annotation.Transactional;

@Transactional
public class Fine {
    private final NoteRepository notes;
    private final Reader reader;
    private final EntityManager entities;

    public Fine(NoteRepository notes, Reader reader, EntityManager entities) {
        this.notes = notes;
        this.reader = reader;
        this.entities = entities;
    }

    public Note clearingQuery(Long id, String title) {
        notes.findById(id).orElseThrow();
        notes.renameAndClear(id, title);
        return notes.findById(id).orElseThrow();
    }

    public Note clearedByLaterQuery(Long id, String title) {
        notes.findById(id).orElseThrow();
        notes.vote(id);
        notes.renameAndClear(id, title);
        return notes.findById(id).orElseThrow();
    }

    public Note clearedByHand(Long id, String title) {
        notes.findById(id).orElseThrow();
        notes.rename(id, title);
        entities.clear();
        return notes.findById(id).orElseThrow();
    }

    public Note clearedInHelper(Long id, String title) {
        notes.findById(id).orElseThrow();
        notes.rename(id, title);
        forget();
        return notes.findById(id).orElseThrow();
    }

    public Note freshReader(Long id, String title) {
        notes.findById(id).orElseThrow();
        notes.rename(id, title);
        return reader.fresh(id);
    }

    public Note separateReader(Long id, String title) {
        notes.findById(id).orElseThrow();
        notes.rename(id, title);
        return reader.apart(id);
    }

    public Note refreshed(Long id, String title) {
        notes.findById(id).orElseThrow();
        notes.rename(id, title);
        Note note = notes.findById(id).orElseThrow();
        entities.refresh(note);
        return note;
    }

    public Note nothingLoaded(Long id, String title) {
        notes.rename(id, title);
        return notes.findById(id).orElseThrow();
    }

    public Note onlyReference(Long id, String title) {
        notes.getReferenceById(id);
        notes.rename(id, title);
        return notes.findById(id).orElseThrow();
    }

    public Note anotherRow(Long id, Long other, String title) {
        notes.findById(id).orElseThrow();
        notes.rename(other, title);
        return notes.findById(id).orElseThrow();
    }

    public Note anotherLoad(Long id, Long other, String title) {
        notes.findById(other).orElseThrow();
        notes.rename(id, title);
        return notes.findById(id).orElseThrow();
    }

    public String otherField(Long id, String title) {
        notes.findById(id).orElseThrow();
        notes.rename(id, title);
        return notes.findById(id).orElseThrow().getOwner();
    }

    public String copiedOtherField(Long id, String title) {
        notes.findById(id).orElseThrow();
        notes.rename(id, title);
        return notes.findById(id).map(NoteCard::of).orElseThrow().owner();
    }

    public String builtOtherField(Long id, String title) {
        notes.findById(id).orElseThrow();
        notes.rename(id, title);
        return new NoteCard(notes.findById(id).orElseThrow()).owner();
    }

    public Note setByHand(Long id, String title) {
        Note note = notes.findById(id).orElseThrow();
        note.setTitle(title);
        notes.rename(id, title);
        return notes.findById(id).orElseThrow();
    }

    public Note setInEntity(Long id, String title) {
        Note note = notes.findById(id).orElseThrow();
        notes.rename(id, title);
        note.rename(title);
        return notes.findById(id).orElseThrow();
    }

    public Note exclusive(Long id, String title) {
        if (notes.findById(id).orElseThrow().isOpen()) {
            notes.rename(id, title);
        } else {
            return notes.findById(id).orElseThrow();
        }
        return null;
    }

    public Note otherRows(Long id) {
        Note note = notes.findById(id).orElseThrow();
        notes.closeOthers(note.getOwner(), id);
        return notes.findById(id).orElseThrow();
    }

    public Note eitherCondition(Long id) {
        Note note = notes.findById(id).orElseThrow();
        notes.closeEither(id, note.getOwner());
        return notes.findById(id).orElseThrow();
    }

    public Note otherEntity(Long id, String title) {
        notes.findById(id).orElseThrow();
        notes.renameTag(id, title);
        return notes.findById(id).orElseThrow();
    }

    public Note inserted(Long id, String title) {
        notes.findById(id);
        notes.insertMissing(id, title);
        return notes.findById(id).orElseThrow();
    }

    public NoteView projection(Long id, String title) {
        notes.findById(id).orElseThrow();
        notes.rename(id, title);
        return notes.findViewById(id).orElseThrow();
    }

    public Note locked(Long id, String title) {
        notes.findById(id).orElseThrow();
        notes.rename(id, title);
        return notes.findByIdAndOwnerNotNull(id).orElseThrow();
    }

    public Note eitherFinder(Long id, String title) {
        notes.findById(id).orElseThrow();
        notes.rename(id, title);
        return notes.findByIdOrTitle(id, title).orElseThrow();
    }

    public Note reassigned(Long id, Long other, String title) {
        notes.findById(id).orElseThrow();
        notes.rename(id, title);
        id = other;
        return notes.findById(id).orElseThrow();
    }

    public void eachOnce(List<Long> ids, String title) {
        Iterator<Long> left = ids.iterator();
        Note last = null;
        while (left.hasNext()) {
            Long id = left.next();
            last = notes.findById(id).orElseThrow();
            if (last.isOpen()) {
                notes.findById(id).ifPresent(note -> note.setTitle(title));
                notes.vote(id);
            }
        }
    }

    public Note onFailure(Long id, String title) {
        notes.findById(id).orElseThrow();
        try {
            notes.rename(id, title);
        } catch (RuntimeException failure) {
            return notes.findById(id).orElseThrow();
        }
        return null;
    }

    @Transactional(propagation = Propagation.NOT_SUPPORTED)
    public Note noTransaction(Long id, String title) {
        notes.findById(id).orElseThrow();
        notes.rename(id, title);
        return notes.findById(id).orElseThrow();
    }

    private void forget() {
        entities.clear();
    }
}
