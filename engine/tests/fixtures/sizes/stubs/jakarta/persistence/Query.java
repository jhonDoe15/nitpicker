package jakarta.persistence;

import java.util.List;

public interface Query {
    Query setMaxResults(int most);

    List<?> getResultList();
}
