package org.assertj.core.api;

public interface Assert<S extends Assert<S, A>, A> {
    S isNotNull();
    S as(String description);
    S isEqualTo(Object expected);
}
