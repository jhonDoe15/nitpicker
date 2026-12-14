package com.example.leaks;

import com.example.testing.ReflectionTestUtils;
import org.junit.jupiter.api.Test;

class ReflectionSetterTest {
    @Test
    void objectLocal() {
        Foo foo = new Foo();
        ReflectionTestUtils.setField(foo, "bar", 1);
        FieldUtils.setFieldValue(foo, "baz", 2);
        foo.run();
    }

    @Test
    void staticTarget() {
        ReflectionTestUtils.setField(Foo.class, "shared", 1);
    }

    @Test
    void singletonTarget() {
        ReflectionTestUtils.setField(Registry.getInstance(), "mode", 1);
    }

    @Test
    void registryMode() {
        Registry.setMode("x");
    }
}
