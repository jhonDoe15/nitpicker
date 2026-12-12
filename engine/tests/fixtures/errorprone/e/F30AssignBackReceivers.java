package e;

import com.google.errorprone.annotations.CheckReturnValue;
import java.util.List;
import java.util.function.Function;
import java.util.function.Supplier;
import java.util.function.Consumer;
import java.util.function.BiConsumer;

@CheckReturnValue
class F30AssignBackReceivers {
    static class Box<T> {
        Box<T> same() { return this; }
        Box<? extends T> wide() { return this; }
        Box<Box<T>> wrap() { return null; }
        T get() { return null; }
        Box<T> first() { return this; }
        List<T> list() { return null; }
    }

    Box<? extends Number> field;
    Box<?> any;
    Box<Box<?>> nested;
    Box<Box<? extends Number>> deep;
    Box<String> plain;

    Box<? extends Number> getBox() { return field; }

    void receivers(Box<? extends Number> p, Box<?> q, Box<? super Integer> low) {
        this.field.same();
        field.same();
        this.any.same();
        any.same();
        p.same();
        q.same();
        low.same();
        p.same().same();
        this.field.same().same();
        getBox().same();
        this.getBox().same();
        nested.same();
        nested.get().same();
        this.nested.get().same();
        deep.get().same();
        deep.get().get();
        p.wide();
        this.field.wide();
        plain.same();
        this.plain.same();
        p.get();
        this.field.get();
        q.get();
        low.get();
        p.list();
        F30AssignBackReceivers.this.field.same();
        F30AssignBackReceivers.this.plain.same();
    }

    static class Holder {
        Box<?> inner;
        Box<String> text;
    }

    void chains(Holder h, Holder[] hs) {
        h.inner.same();
        h.text.same();
        h.inner.same().same();
        hs[0].inner.same();
    }
}
