package org.jooq;

public interface InsertStep extends Query {
    InsertStep values(Object... values);
}
