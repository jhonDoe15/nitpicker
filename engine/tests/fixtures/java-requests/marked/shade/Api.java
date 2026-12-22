package shade;

import com.google.errorprone.annotations.RestrictedApi;

public class Api {
  @RestrictedApi(explanation = "marked")
  public static void call() {}
}
