package stale;

import org.springframework.transaction.annotation.Transactional;
import org.springframework.transaction.support.TransactionOperations;

@Transactional
public class Notes {
    private final NoteRepository notes;
    private final Reader reader;
    private final TransactionOperations separate;

    public Notes(NoteRepository notes, Reader reader, TransactionOperations separate) {
        this.notes = notes;
        this.reader = reader;
        this.separate = separate;
    }

    public Note renamed(Long id, String title) {
        Note note = notes.findById(id).orElseThrow();
        if (!note.isOpen()) {
            throw new IllegalStateException();
        }
        if (notes.rename(id, title) == 0) {
            throw new IllegalStateException();
        }
        return notes.findById(id).orElse(null);
    }

    public String ownIdentifier(Long id, String title) {
        Note note = notes.findById(id).orElseThrow();
        if (note.getTitle() == null) {
            notes.rename(note.getId(), title);
            note = notes.findById(id).orElseThrow();
        }
        return "/notes/" + note.getTitle();
    }

    public int otherFinders(Long id) {
        int before = notes.findByIdAndOpenTrue(id).orElseThrow().getVotes();
        notes.vote(id);
        return notes.findById(id).orElseThrow().getVotes() - before;
    }

    public Note foundByTitle(String title) {
        Note note = notes.findByTitle(title).orElseThrow();
        notes.vote(note.getId());
        return notes.findById(note.getId()).orElse(note);
    }

    public String columns(Long id, String state) {
        notes.findById(id).orElseThrow();
        notes.move(id, state);
        return notes.findById(id).map(Note::getState).orElseThrow();
    }

    public String throughHelpers(Long id, String title) {
        Note note = require(id);
        renameOpen(note, id, title);
        note = require(id);
        return note.getTitle();
    }

    public String mapped(Long id, String title) {
        view(id);
        notes.rename(id, title);
        return view(id);
    }

    public Note throughBean(Long id, String title) {
        reader.joined(id);
        notes.rename(id, title);
        return reader.joined(id);
    }

    public Note separateUpdate(Long id, String title) {
        Note note = notes.findById(id).orElseThrow();
        separate.execute(status -> notes.rename(note.getId(), title));
        return notes.findById(id).orElseThrow();
    }

    public Note eitherQuery(Long id, boolean up) {
        notes.findById(id).orElseThrow();
        if (up) {
            notes.vote(id);
        } else {
            notes.rename(id, "down");
        }
        return notes.findById(id).orElseThrow();
    }

    public String copied(Long id, String title) {
        notes.findById(id).orElseThrow();
        notes.rename(id, title);
        return notes.findById(id).map(NoteCard::of).orElseThrow().title();
    }

    public NoteCard built(Long id, String title) {
        notes.findById(id).orElseThrow();
        notes.rename(id, title);
        return new NoteCard(notes.findById(id).orElseThrow());
    }

    private Note require(Long id) {
        return notes.findById(id).orElseThrow(() -> new IllegalArgumentException("note " + id));
    }

    private void renameOpen(Note note, Long id, String title) {
        if (note.isOpen()) {
            notes.rename(id, title);
        }
    }

    private String view(Long id) {
        return notes.findById(id).map(this::text).orElseThrow();
    }

    private String text(Note note) {
        return note.getOwner() + ": " + note.getTitle();
    }
}
