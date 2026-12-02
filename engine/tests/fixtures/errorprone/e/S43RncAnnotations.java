import androidx.annotation.NonNull;
import java.util.List;
import java.util.Map;
import java.util.Set;

public class S43RncAnnotations {
  @javax.annotation.Nullable
  List<String> javaxNullable() {
    return null;
  }

  @org.jspecify.annotations.Nullable List<String> jspecifyNullable() {
    return null;
  }

  @NonNull
  List<String> nonNull() {
    return null;
  }

  @org.jspecify.annotations.NonNull List<String> typeNonNull() {
    return null;
  }

  @javax.annotation.Nullable
  @NonNull
  List<String> bothDeclaration() {
    return null;
  }

  @org.jspecify.annotations.Nullable
  @NonNull
  List<String> typeUseBeatsDeclaration() {
    return null;
  }

  @org.jspecify.annotations.Nullable
  @org.jspecify.annotations.NonNull
  List<String> bothTypeUse() {
    return null;
  }

  @javax.annotation.CheckForNull
  Set<String> checkForNull() {
    return null;
  }

  @Deprecated
  Map<String, String> unrelated() {
    return null;
  }

  List<@org.jspecify.annotations.Nullable String> onTypeArgument() {
    return null;
  }

  @SuppressWarnings("ReturnsNullCollection")
  List<String> suppressed() {
    return null;
  }
}
