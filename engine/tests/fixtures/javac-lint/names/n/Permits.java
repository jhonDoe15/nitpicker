package n;

sealed interface Shape<X> permits Round, Shape.Flat, n.Last {
    final class Flat<X> implements Shape<X> {}
}

record Round<X>(X x) implements Shape<X> {}

final class Last<X> extends Base implements Shape<X> {}

sealed class Base<B> permits Last {}
