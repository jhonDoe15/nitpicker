package javax.jdo;

import java.util.Collection;

public interface PersistenceManager {
    Query newQuery(String query);

    Query newQuery(String language, Object query);

    Query newQuery(Class cls, String filter);

    Query newQuery(Extent extent, String filter);

    Query newQuery(Class cls, Collection candidates, String filter);

    Query newQuery(Class cls);

    Query newNamedQuery(Class cls, String name);
}
