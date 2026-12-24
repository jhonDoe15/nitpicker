package stale;

public class Plain {
    private final NoteRepository notes;

    public Plain(NoteRepository notes) {
        this.notes = notes;
    }

    public Note renamed(Long id, String title) {
        notes.findById(id).orElseThrow();
        notes.rename(id, title);
        return notes.findById(id).orElseThrow();
    }
}
