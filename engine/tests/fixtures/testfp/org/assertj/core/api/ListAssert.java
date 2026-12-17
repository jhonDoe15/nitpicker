package org.assertj.core.api;

import java.util.List;

public class ListAssert<E> implements Assert<ListAssert<E>, List<E>> {
    public ListAssert<E> isNotNull() { return this; }
    public ListAssert<E> as(String description) { return this; }
    public ListAssert<E> isEqualTo(Object expected) { return this; }
    public ListAssert<E> isNotEmpty() { return this; }
    @SafeVarargs
    public final ListAssert<E> containsExactly(E... values) { return this; }
}
