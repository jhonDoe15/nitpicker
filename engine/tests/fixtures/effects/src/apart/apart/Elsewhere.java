package apart;

import java.util.List;
import quiet.Handlers;
import quiet.Note;

/** A loop in another module over a helper whose I/O only its `catch` reaches: that module's summary is the full one. */
public class Elsewhere {
    public void keepEach(Handlers handlers, List<Note> all) {
        for (Note note : all) {
            handlers.keepOnFailure(note);
        }
    }
}
