package p;
import lombok.NonNull;
public record R(@NonNull String[] names, @NonNull java.util.Date when) {
}
