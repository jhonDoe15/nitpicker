package p;
import java.util.Set;
import lombok.AllArgsConstructor;
import lombok.NonNull;
@AllArgsConstructor
@lombok.Getter
public class Book {
    @NonNull
    private String title;
    private Set<String> authors;
}
