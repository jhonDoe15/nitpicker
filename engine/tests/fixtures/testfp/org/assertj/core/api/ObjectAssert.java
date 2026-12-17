package org.assertj.core.api;

public class ObjectAssert<A> implements Assert<ObjectAssert<A>, A> {
    public ObjectAssert<A> isNotNull() { return this; }
    public ObjectAssert<A> as(String description) { return this; }
    public ObjectAssert<A> isEqualTo(Object expected) { return this; }
}
