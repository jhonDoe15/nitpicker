package lib4;
@FunctionalInterface
public interface Make<T extends Enum<T>> { Obs<? super T> make(T t); }
