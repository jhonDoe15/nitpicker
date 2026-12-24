package quiet;

import jakarta.persistence.Entity;
import jakarta.persistence.OneToMany;
import java.util.List;

@Entity
public class Shelf {
    long id;
    @OneToMany
    private List<Note> notes;

    public List<Note> getNotes() {
        return notes;
    }
}
