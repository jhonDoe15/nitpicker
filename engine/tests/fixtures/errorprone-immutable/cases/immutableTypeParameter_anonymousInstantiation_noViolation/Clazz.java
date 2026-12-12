import com.google.errorprone.annotations.ImmutableTypeParameter;

class Clazz {
  private static final GenericWithImmutableParam<String> value =
      new GenericWithImmutableParam<String>() {};
}
