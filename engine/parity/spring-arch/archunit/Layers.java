import com.tngtech.archunit.core.domain.Dependency;
import com.tngtech.archunit.core.domain.JavaClass;
import com.tngtech.archunit.core.domain.JavaClasses;
import com.tngtech.archunit.core.domain.JavaCodeUnit;
import com.tngtech.archunit.core.domain.JavaCodeUnitAccess;
import com.tngtech.archunit.core.domain.JavaField;
import com.tngtech.archunit.core.domain.JavaMethod;
import com.tngtech.archunit.core.domain.JavaModifier;
import com.tngtech.archunit.core.domain.JavaParameterizedType;
import com.tngtech.archunit.core.domain.JavaType;
import com.tngtech.archunit.core.domain.JavaWildcardType;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;
import java.util.stream.Stream;

final class Layers {
  static final String CONTROLLER_REPOSITORY = "spring-controller-repository";
  static final String CONTROLLER_ENTITY = "spring-controller-entity";
  static final String SERVICE_WEB = "spring-service-web";
  static final String CONTROLLER_CONTROLLER = "spring-controller-controller";
  static final String REPOSITORY_SERVICE = "spring-repository-service";
  private static final String CLASS_LITERAL = "java.lang.Class";
  private static final List<String> HANDLER_ANNOTATIONS =
      List.of(
          "org.springframework.web.bind.annotation.RequestMapping",
          "org.springframework.web.bind.annotation.ModelAttribute");

  private Layers() {}

  static void check(JavaClasses main, Roles roles, Set<Found> sink) {
    for (JavaClass type : main) {
      JavaClass owner = Spring.owner(type);
      if (roles.isController(owner)) {
        controllerDependsOnRepository(type, roles, sink);
        controllerHoldsController(type, roles, sink);
        entityInSignature(type, sink);
      }
      if (roles.isService(owner) || roles.isRepository(owner)) {
        dependsOnWebLayer(type, roles, sink);
      }
      if (roles.isRepository(owner)) {
        repositoryDependsOnService(type, roles, sink);
      }
    }
  }

  private static void controllerDependsOnRepository(JavaClass type, Roles roles, Set<Found> sink) {
    for (Dependency dependency : type.getDirectDependenciesFromSelf()) {
      if (roles.isDataAccess(dependency.getTargetClass())) {
        Found.add(sink, CONTROLLER_REPOSITORY, type, dependency.getTargetClass().getName());
      }
    }
  }

  private static void controllerHoldsController(JavaClass type, Roles roles, Set<Found> sink) {
    JavaClass owner = Spring.owner(type);
    heldTypes(type).stream()
        .filter(target -> roles.isController(target) && !Spring.owner(target).equals(owner))
        .forEach(target -> Found.add(sink, CONTROLLER_CONTROLLER, type, target.getName()));
  }

  private static Set<JavaClass> heldTypes(JavaClass type) {
    Set<JavaClass> types = new LinkedHashSet<>();
    for (JavaField field : type.getFields()) {
      if (!field.getModifiers().contains(JavaModifier.SYNTHETIC)) {
        collectTypes(field.getType(), types);
      }
    }
    for (JavaCodeUnit codeUnit : type.getCodeUnits()) {
      if (!codeUnit.getModifiers().contains(JavaModifier.SYNTHETIC)) {
        codeUnit.getParameterTypes().forEach(parameter -> collectTypes(parameter, types));
      }
    }
    type.getConstructorCallsFromSelf().forEach(call -> types.add(call.getTargetOwner()));
    return types;
  }

  private static void collectTypes(JavaType type, Set<JavaClass> types) {
    if (type instanceof JavaParameterizedType) {
      JavaClass raw = type.toErasure();
      types.add(raw);
      if (!raw.getName().equals(CLASS_LITERAL)) {
        ((JavaParameterizedType) type)
            .getActualTypeArguments()
            .forEach(argument -> collectTypes(argument, types));
      }
    } else if (type instanceof JavaWildcardType) {
      ((JavaWildcardType) type).getUpperBounds().forEach(bound -> collectTypes(bound, types));
      ((JavaWildcardType) type).getLowerBounds().forEach(bound -> collectTypes(bound, types));
    } else if (type instanceof JavaClass) {
      types.add(((JavaClass) type).getBaseComponentType());
    } else {
      types.add(type.toErasure().getBaseComponentType());
    }
  }

  private static void repositoryDependsOnService(JavaClass type, Roles roles, Set<Found> sink) {
    Set<JavaClass> targets = heldTypes(type);
    type.getConstructorReferencesFromSelf().forEach(call -> targets.add(call.getTargetOwner()));
    Stream.<JavaCodeUnitAccess<?>>concat(
            type.getMethodCallsFromSelf().stream(), type.getMethodReferencesFromSelf().stream())
        .filter(
            call ->
                call.getTarget()
                    .resolveMember()
                    .map(method -> !method.getModifiers().contains(JavaModifier.STATIC))
                    .orElse(true))
        .forEach(call -> targets.add(call.getTargetOwner()));
    for (JavaClass target : targets) {
      if (roles.isService(target) && !Spring.owner(target).equals(Spring.owner(type))) {
        Found.add(sink, REPOSITORY_SERVICE, type, target.getName());
      }
    }
  }

  private static void entityInSignature(JavaClass type, Set<Found> sink) {
    for (JavaMethod method : hierarchyMethods(type)) {
      if (HANDLER_ANNOTATIONS.stream().noneMatch(method::isMetaAnnotatedWith)) {
        continue;
      }
      signatureTypes(method).stream()
          .filter(Spring::isEntity)
          .forEach(
              entity ->
                  Found.add(
                      sink, CONTROLLER_ENTITY, type, method.getName() + ":" + entity.getName()));
    }
  }

  private static Set<JavaMethod> hierarchyMethods(JavaClass type) {
    Set<JavaMethod> methods = new LinkedHashSet<>(type.getMethods());
    type.getAllRawSuperclasses().forEach(superclass -> methods.addAll(superclass.getMethods()));
    type.getAllRawInterfaces().forEach(implemented -> methods.addAll(implemented.getMethods()));
    return methods;
  }

  private static Set<JavaClass> signatureTypes(JavaCodeUnit codeUnit) {
    Set<JavaClass> types = new LinkedHashSet<>(codeUnit.getReturnType().getAllInvolvedRawTypes());
    for (JavaType parameter : codeUnit.getParameterTypes()) {
      types.addAll(parameter.getAllInvolvedRawTypes());
    }
    return types;
  }

  private static void dependsOnWebLayer(JavaClass type, Roles roles, Set<Found> sink) {
    for (Dependency dependency : type.getDirectDependenciesFromSelf()) {
      JavaClass target = dependency.getTargetClass();
      if (roles.isWebLayer(target) && !Spring.owner(target).equals(Spring.owner(type))) {
        Found.add(sink, SERVICE_WEB, type, target.getName());
      }
    }
    ownSignatureTypes(type).stream()
        .filter(Spring::isResponseEntity)
        .forEach(target -> Found.add(sink, SERVICE_WEB, type, target.getName()));
  }

  private static Set<JavaClass> ownSignatureTypes(JavaClass type) {
    Set<JavaClass> types = new LinkedHashSet<>();
    Set<JavaCodeUnit> outbound = Outbound.of(type, true);
    for (JavaField field : outbound.isEmpty() ? type.getFields() : Set.<JavaField>of()) {
      types.addAll(field.getType().getAllInvolvedRawTypes());
    }
    for (JavaCodeUnit codeUnit : type.getCodeUnits()) {
      if (!outbound.contains(codeUnit)) {
        types.addAll(signatureTypes(codeUnit));
      }
    }
    return types;
  }
}
