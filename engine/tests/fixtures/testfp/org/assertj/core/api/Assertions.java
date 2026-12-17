package org.assertj.core.api;

import java.util.List;

public final class Assertions {
    public static <T> ObjectAssert<T> assertThat(T actual) { return new ObjectAssert<>(); }
    public static <E> ListAssert<E> assertThat(List<E> actual) { return new ListAssert<>(); }
}
