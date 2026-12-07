package lib;
public class Holder<V extends Number> { public Box<? super V> get() { return new Box<V>(); } public void set(Box<? super V> b) {} }
