package org.jooq;

import java.util.List;

public interface DSLContext {
    InsertStep insertInto(Object table);

    ResultQuery selectFrom(Object table);

    Batch batch(List<? extends Query> queries);

    int execute(String sql);

    void batched(Runnable work);
}
