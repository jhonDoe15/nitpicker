package scala.collection.generic;

public abstract class GenericCompanion<CC extends scala.collection.GenTraversable> {
    public native <A> CC apply(scala.collection.Seq<A> elems);
}
