import com.tngtech.archunit.core.domain.JavaClass;
import com.tngtech.archunit.core.domain.JavaCodeUnit;
import com.tngtech.archunit.core.domain.JavaCodeUnitAccess;
import com.tngtech.archunit.core.domain.JavaModifier;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.function.BiPredicate;
import java.util.stream.Collectors;
import java.util.stream.Stream;

final class Outbound {
  private static final List<String> CLIENTS =
      List.of(
          "org.springframework.web.client.RestOperations",
          "org.springframework.web.client.RestTemplate",
          "org.springframework.web.client.RestClient",
          "org.springframework.web.reactive.function.client.WebClient",
          "org.springframework.web.reactive.function.client.ClientResponse",
          "org.springframework.web.reactive.function.client.ExchangeFunction",
          "org.springframework.web.service.invoker.HttpExchangeAdapter");
  private static final Set<String> ENTITIES =
      Set.of(
          "org.springframework.http.ResponseEntity",
          "org.springframework.http.HttpEntity",
          "org.springframework.http.RequestEntity");
  private static final String KOTLIN_EXTENSIONS = "ExtensionsKt";
  private static final String FALLBACK = "fallbackMethod";
  private static final String RECOVER = "org.springframework.retry.annotation.Recover";

  private Outbound() {}

  static Set<JavaCodeUnit> of(JavaClass type, boolean entity) {
    Set<JavaCodeUnit> senders =
        type.getCodeUnits().stream()
            .filter(
                unit -> sends(unit, entity) || handsOver(unit, entity) || sendsAbove(unit, entity))
            .collect(Collectors.toSet());
    if (senders.isEmpty()) {
      return Set.of();
    }
    Set<JavaCodeUnit> callers =
        closure(type, senders, (at, other) -> passesEntity(at) && runs(other, at));
    Set<JavaCodeUnit> found = closure(type, callers, Outbound::runs);
    type.getCodeUnits().stream().filter(unit -> unit.isAnnotatedWith(RECOVER)).forEach(found::add);
    return found;
  }

  private static boolean isClient(JavaClass owner) {
    JavaClass outer = Spring.owner(owner);
    String name = outer.getName();
    String extended =
        name.endsWith(KOTLIN_EXTENSIONS)
            ? name.substring(0, name.length() - KOTLIN_EXTENSIONS.length())
            : name;
    return CLIENTS.stream()
        .anyMatch(client -> extended.equals(client) || outer.isAssignableTo(client));
  }

  private static boolean handlesEntity(JavaCodeUnitAccess<?> call) {
    String full = call.getTarget().getName();
    String name = full.startsWith("await") ? full.substring("await".length()) : full;
    return name.contains("Entity")
        || name.toLowerCase(Locale.ROOT).startsWith("exchange")
        || name.equals("execute")
        || Stream.concat(
                Stream.of(call.getTarget().getRawReturnType()),
                call.getTarget().getRawParameterTypes().stream())
            .anyMatch(Spring::isResponseEntity);
  }

  private static Stream<JavaCodeUnitAccess<?>> targets(JavaCodeUnit unit) {
    return Stream.<Set<? extends JavaCodeUnitAccess<?>>>of(
            unit.getMethodCallsFromSelf(),
            unit.getConstructorCallsFromSelf(),
            unit.getMethodReferencesFromSelf(),
            unit.getConstructorReferencesFromSelf())
        .flatMap(Set::stream);
  }

  private static boolean sends(JavaCodeUnit unit, boolean entity) {
    return targets(unit)
        .anyMatch(call -> isClient(call.getTargetOwner()) && (!entity || handlesEntity(call)));
  }

  private static boolean handsOver(JavaCodeUnit unit, boolean entity) {
    JavaClass type = unit.getOwner();
    return Stream.concat(
            unit.getConstructorCallsFromSelf().stream(),
            unit.getConstructorReferencesFromSelf().stream())
        .map(JavaCodeUnitAccess::getTargetOwner)
        .filter(made -> !made.equals(type) && Spring.owner(made).equals(Spring.owner(type)))
        .anyMatch(made -> made.getCodeUnits().stream().anyMatch(inner -> sends(inner, entity)));
  }

  private static boolean sendsAbove(JavaCodeUnit unit, boolean entity) {
    JavaClass type = unit.getOwner();
    Set<JavaClass> related = new HashSet<>(type.getAllRawSuperclasses());
    related.add(type);
    return targets(unit)
        .filter(call -> related.contains(call.getTargetOwner()))
        .flatMap(call -> call.getTarget().resolveMember().stream())
        .filter(target -> !target.getOwner().equals(type) && related.contains(target.getOwner()))
        .anyMatch(target -> of(target.getOwner(), entity).contains(target));
  }

  private static boolean runs(JavaCodeUnit from, JavaCodeUnit to) {
    return targets(from)
            .anyMatch(
                call ->
                    call.getTargetOwner().equals(to.getOwner())
                        && call.getTarget().getName().equals(to.getName())
                        && call.getTarget().getRawParameterTypes().equals(to.getRawParameterTypes())
                        && call.getTarget().getRawReturnType().equals(to.getRawReturnType()))
        || from.getAnnotations().stream()
            .anyMatch(
                annotation ->
                    annotation
                        .get(FALLBACK)
                        .map(value -> value.equals(to.getName()))
                        .orElse(false));
  }

  private static boolean passesEntity(JavaCodeUnit unit) {
    return unit.getModifiers().contains(JavaModifier.SYNTHETIC)
        || Stream.concat(
                unit.getReturnType().getAllInvolvedRawTypes().stream(),
                unit.getParameterTypes().stream()
                    .flatMap(parameter -> parameter.getAllInvolvedRawTypes().stream()))
            .anyMatch(involved -> ENTITIES.contains(involved.getName()));
  }

  private static Set<JavaCodeUnit> closure(
      JavaClass type, Set<JavaCodeUnit> start, BiPredicate<JavaCodeUnit, JavaCodeUnit> next) {
    Set<JavaCodeUnit> found = new HashSet<>(start);
    Set<JavaCodeUnit> added = start;
    while (!added.isEmpty()) {
      Set<JavaCodeUnit> from = added;
      added =
          type.getCodeUnits().stream()
              .filter(unit -> !found.contains(unit))
              .filter(unit -> from.stream().anyMatch(at -> next.test(at, unit)))
              .collect(Collectors.toSet());
      found.addAll(added);
    }
    return found;
  }
}
