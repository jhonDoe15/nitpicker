import com.google.errorprone.annotations.ImmutableTypeParameter;

class ChildGenericWithImmutableParam<@ImmutableTypeParameter T>
    implements GenericWithImmutableParamIface<T> {}
