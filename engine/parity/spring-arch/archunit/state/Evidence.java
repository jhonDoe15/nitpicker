import com.tngtech.archunit.core.domain.JavaAnnotation;
import com.tngtech.archunit.core.domain.JavaClass;
import com.tngtech.archunit.core.domain.JavaField;
import com.tngtech.archunit.core.domain.JavaMethod;
import com.tngtech.archunit.core.domain.JavaParameterizedType;
import com.tngtech.archunit.core.domain.JavaType;
import com.tngtech.archunit.core.domain.JavaTypeVariable;
import com.tngtech.archunit.core.domain.JavaWildcardType;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.stream.Stream;

final class Evidence {
  private static final String MAPPING = "org.springframework.web.bind.annotation.RequestMapping";
  private static final Set<String> ADMIN_SEGMENTS = Set.of("admin", "management");
  private static final Set<String> METERS =
      Set.of(
          "io.micrometer.core.instrument.Counter",
          "io.micrometer.core.instrument.Timer",
          "io.micrometer.core.instrument.Gauge",
          "io.micrometer.core.instrument.DistributionSummary",
          "io.micrometer.core.instrument.LongTaskTimer",
          "io.micrometer.core.instrument.Meter",
          "io.github.bucket4j.Bucket",
          "io.github.bucket4j.BlockingBucket",
          "com.google.common.util.concurrent.RateLimiter",
          "io.github.resilience4j.ratelimiter.RateLimiter",
          "java.util.concurrent.Semaphore",
          "java.util.concurrent.atomic.AtomicInteger",
          "java.util.concurrent.atomic.AtomicLong",
          "java.util.concurrent.atomic.LongAdder");

  private Evidence() {}

  static boolean adminOnly(List<JavaMethod> declarations) {
    return declarations.stream()
        .flatMap(found -> Stream.concat(found.getAnnotations().stream(), found.getOwner().getAnnotations().stream()))
        .filter(Evidence::isMapping)
        .flatMap(annotation -> Stream.of("value", "path").flatMap(element -> paths(annotation, element)))
        .flatMap(path -> Arrays.stream(path.split("/")))
        .anyMatch(segment -> ADMIN_SEGMENTS.contains(segment.toLowerCase(Locale.ROOT)));
  }

  static boolean holdsMeters(JavaField field) {
    JavaType type = field.getType();
    if (!(type instanceof JavaParameterizedType) || !field.getRawType().isAssignableTo(Map.class)) {
      return false;
    }
    List<JavaType> arguments = ((JavaParameterizedType) type).getActualTypeArguments();
    if (arguments.isEmpty()) {
      return false;
    }
    JavaType value = arguments.get(arguments.size() - 1);
    if (value instanceof JavaWildcardType) {
      List<JavaType> bounds = ((JavaWildcardType) value).getUpperBounds();
      value = bounds.isEmpty() ? value : bounds.get(0);
    }
    return !(value instanceof JavaWildcardType) && !(value instanceof JavaTypeVariable)
        && METERS.contains(value.toErasure().getName());
  }

  private static boolean isMapping(JavaAnnotation<?> annotation) {
    JavaClass type = annotation.getRawType();
    return type.getName().equals(MAPPING) || type.isMetaAnnotatedWith(MAPPING);
  }

  private static Stream<String> paths(JavaAnnotation<?> annotation, String element) {
    return annotation.tryGetExplicitlyDeclaredProperty(element).stream()
        .flatMap(value -> value instanceof String[] ? Arrays.stream((String[]) value) : Stream.of(value))
        .filter(String.class::isInstance)
        .map(String.class::cast);
  }
}
