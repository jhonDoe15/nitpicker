package w;

interface Open<K, V> {
    void take(K key, V value);
}

class Plain<T> {}
class Capped<T extends Number> {}
class Two<X, Y extends X> {}
class Explicit<T extends java.lang.Object> {}
class NamedObject<Object, T extends Object> {}
class Object {}
class CustomObject<T extends Object> {}
