package w;

public class Bounds<U> {
    Two<Number, ? super U> variable;
    Capped<? super U> field;
    NamedObject<Number, ? super U> namedObject;
    Explicit<? super U> explicit;
    CustomObject<? super U> custom;
}
