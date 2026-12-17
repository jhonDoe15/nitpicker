package quiet;

/** Replaces a check that only reads memory with a query. */
public class RemoteSiteRepository extends SiteRepository {
    private final NoteRepository notes;

    public RemoteSiteRepository(NoteRepository notes) {
        super(notes);
        this.notes = notes;
    }

    @Override
    public boolean known(long id) {
        return notes.findById(id) != null;
    }
}
