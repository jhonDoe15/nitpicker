package quiet;

import java.util.List;
import org.springframework.web.client.RestOperations;

/**
 * I/O a `catch` reaches is I/O of the loop, like I/O in the `try` or in a `finally`: the exception can be the usual
 * path. Under a lock, a remote call in a `catch` still holds the lock.
 */
public class Handlers {
    private final NoteRepository notes;
    private final RestOperations rest;

    public Handlers(NoteRepository notes, RestOperations rest) {
        this.notes = notes;
        this.rest = rest;
    }

    void alertOnFailure(Note note) {
        try {
            check(note);
        } catch (IllegalStateException failure) {
            rest.getForObject("/alerts", String.class);
        }
    }

    public synchronized void lockedOnFailure(Note note) {
        alertOnFailure(note);
    }

    public Note keepOnFailure(Note note) {
        try {
            check(note);
            return note;
        } catch (IllegalStateException failure) {
            notes.save(note);
        }
        return null;
    }

    Note keepInTry(Note note) {
        try {
            return notes.save(note);
        } catch (IllegalStateException failure) {
            return null;
        }
    }

    Note keepFinally(Note note) {
        try {
            check(note);
        } finally {
            notes.save(note);
        }
        return note;
    }

    public void onFailureEach(List<Note> all) {
        for (Note note : all) {
            keepOnFailure(note);
        }
    }

    public void inTryEach(List<Note> all) {
        for (Note note : all) {
            keepInTry(note);
        }
    }

    public void finallyEach(List<Note> all) {
        for (Note note : all) {
            keepFinally(note);
        }
    }

    public void handlerInLoop(List<Note> all) {
        for (Note note : all) {
            try {
                check(note);
            } catch (IllegalStateException failure) {
                notes.save(note);
                all.forEach(other -> notes.findById(other.id));
            }
        }
    }

    private static void check(Note note) {
        if (note.text == null) {
            throw new IllegalStateException("blank text");
        }
    }
}
