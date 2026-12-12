package m;

import java.util.function.Consumer;
import nowhere.Base;
import nowhere.Other;

interface Arrays<T> {
    <U extends Number> void j(U[] u);
}

abstract class BothOverloads<B> implements Arrays<B> {
    public <Z extends Number> void j(Z[] u) {}

    public void j(Number[] u) {}
}

abstract class ErasedOnly<B> implements Arrays<B> {
    public void j(Number[] u) {}
}

abstract class OtherBound implements Arrays<String> {
    public <W> void j(W[] u) {}
}

class Holder<Q> {
    void m(Q q) {}
}

class ErasedVariable<Q> extends Holder<Q> {
    void m(Object q) {}
}

class RawHolder extends Holder {
    void m(Object q) {}
}

class StringHolder extends Holder<String> {
    void m(String q) {}
}

class UnknownSuper extends Base {
    void a(Other o) {}
}

abstract class NarrowConsumer implements Iterable<String> {
    public void forEach(Consumer<String> action) {}
}

abstract class SuperConsumer implements Iterable<String> {
    public void forEach(Consumer<? super String> action) {}
}

abstract class RawConsumer implements Iterable {
    public void forEach(Consumer action) {}
}

interface Clash<X> {
    boolean equals(X x);
}
