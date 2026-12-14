package scala;

public abstract class LowPriorityImplicits {
    public native <T> scala.collection.mutable.WrappedArray<T> wrapRefArray(T[] xs);
}
