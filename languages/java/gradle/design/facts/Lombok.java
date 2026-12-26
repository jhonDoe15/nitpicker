package nitpicker.designfacts.facts;

import com.sun.source.tree.AnnotationTree;
import com.sun.source.tree.ModifiersTree;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Set;
import javax.lang.model.element.Modifier;
import nitpicker.designfacts.model.FieldInfo;
import nitpicker.designfacts.model.MethodInfo;
import nitpicker.designfacts.model.TypeInfo;
import nitpicker.designfacts.syntax.Names;

public final class Lombok {
  private static final String GETTER = "Getter";
  private static final List<String> REPLACING =
      List.of("Setter", "AllArgsConstructor", "Builder", "With", "Data");

  private Lombok() {}

  public static boolean disabledBy(Path directory, Path root) {
    Path current = directory;
    while (current != null && current.startsWith(root)) {
      if (renamesAccessors(current.resolve("lombok.config"))) {
        return true;
      }
      current = current.getParent();
    }
    return false;
  }

  private static boolean renamesAccessors(Path config) {
    if (!Files.isRegularFile(config)) {
      return false;
    }
    try {
      String text = new String(Files.readAllBytes(config), StandardCharsets.UTF_8);
      return text.contains("lombok.accessors") || text.contains("lombok.getter");
    } catch (IOException unreadable) {
      return true;
    }
  }

  public static void apply(TypeInfo type) {
    if (!type.unit.lombok) {
      return;
    }
    ModifiersTree modifiers = type.tree.getModifiers();
    boolean value = Names.hasAnnotation(modifiers, "Value");
    boolean data = Names.hasAnnotation(modifiers, "Data");
    String defaults = annotationText(modifiers, "FieldDefaults");
    boolean privateFields = value || defaults.contains("PRIVATE");
    boolean finalFields = value || defaults.replace(" ", "").contains("makeFinal=true");
    boolean replaceable =
        !value && REPLACING.stream().anyMatch(name -> Names.hasAnnotation(modifiers, name));
    type.annotate(new TypeInfo.Lombok(value || data, privateFields, finalFields, replaceable));
  }

  public static void addGetters(TypeInfo type) {
    ModifiersTree classModifiers = type.tree.getModifiers();
    if (!type.unit.lombok || Names.hasAnnotation(classModifiers, "Accessors")) {
      return;
    }
    boolean wholeClass = type.lombok().data() || Names.hasAnnotation(classModifiers, GETTER);
    for (FieldInfo field : List.copyOf(type.fields)) {
      boolean annotated = Names.hasAnnotation(field.tree.getModifiers(), GETTER);
      if ((annotated || wholeClass) && keepsNames(field)) {
        addGetter(type, field, flagsFor(levelOf(field, classModifiers)));
      }
    }
  }

  private static String levelOf(FieldInfo field, ModifiersTree classModifiers) {
    ModifiersTree own = field.tree.getModifiers();
    return annotationText(Names.hasAnnotation(own, GETTER) ? own : classModifiers, GETTER);
  }

  private static boolean keepsNames(FieldInfo field) {
    return !(field.isStatic || Names.hasAnnotation(field.tree.getModifiers(), "Accessors"));
  }

  private static void addGetter(TypeInfo type, FieldInfo field, Set<Modifier> flags) {
    String name = getterName(field);
    if (!(flags.isEmpty() || type.declaresGetter(name))) {
      int line = type.unit.line(field.tree);
      MethodInfo.Getter getter =
          new MethodInfo.Getter(name, field.tree.getType(), field.name, flags, line);
      type.methods.add(new MethodInfo(type, getter));
    }
  }

  private static Set<Modifier> flagsFor(String level) {
    if (level.contains("NONE") || level.contains("PRIVATE") || level.contains("PACKAGE")) {
      return Set.of();
    }
    return Set.of(level.contains("PROTECTED") ? Modifier.PROTECTED : Modifier.PUBLIC);
  }

  public static String getterName(FieldInfo field) {
    String name = field.name;
    boolean primitive = "boolean".equals(String.valueOf(field.tree.getType()));
    if (!primitive) {
      return "get" + Names.capitalize(name);
    }
    boolean prefixed =
        name.length() > 2 && name.startsWith("is") && Character.isUpperCase(name.charAt(2));
    return prefixed ? name : "is" + Names.capitalize(name);
  }

  private static String annotationText(ModifiersTree modifiers, String name) {
    for (AnnotationTree annotation : modifiers.getAnnotations()) {
      if (Names.annotationName(annotation).equals(name)) {
        return annotation.toString();
      }
    }
    return "";
  }
}
