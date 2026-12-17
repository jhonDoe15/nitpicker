class NestedNamesTest {
    @Nested
    class findByCustomer {
        @Nested
        class whenEmpty {}
    }
    @org.junit.jupiter.api.Nested
    class findById {}
    @Nested
    class a {}
    class plainInner {}
    @Nested
    class find_by_customer {}
    @Nested
    interface nestedInterface {}
    @Nested
    enum nestedEnum {}
    @Nested
    record nestedRecord() {}
    void helper() {
        @Nested
        class localNested {}
    }
}
