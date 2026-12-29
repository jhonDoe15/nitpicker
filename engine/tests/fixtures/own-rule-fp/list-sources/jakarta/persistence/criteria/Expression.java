package jakarta.persistence.criteria;

import java.util.Collection;

public interface Expression<T> {
    Object in(Collection<?> values);
}
