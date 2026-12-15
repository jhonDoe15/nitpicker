package apart;

import java.util.List;
import quiet.Audit;
import quiet.Note;

/**
 * A loop in another module over a helper whose query a literal argument rules out: the module reads only that
 * helper's summary, not its body, so the query still counts.
 */
public class Afar {
    public void creditEach(Audit audit, List<Note> all) {
        for (Note note : all) {
            audit.credit(note, null);
        }
    }
}
