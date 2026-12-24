package stale;

public record NoteCard(Long id, String title, String owner) {
    public NoteCard(Note note) {
        this(note.getId(), note.getTitle(), note.getOwner());
    }

    public static NoteCard of(Note note) {
        return new NoteCard(note.getId(), note.getTitle(), note.getOwner());
    }
}
