import com.google.errorprone.annotations.Immutable;
import com.google.errorprone.annotations.concurrent.LazyInit;

@Immutable
class Test {
  @LazyInit int a = 42;
}
