import com.google.errorprone.annotations.ImmutableTypeParameter;

class ChildGenericWithImmutableParam<@ImmutableTypeParameter T>
    extends GenericWithImmutableParam<T> {}
