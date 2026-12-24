package nitpicker.kotlinpsi.metrics;

import static nitpicker.kotlinpsi.syntax.Psi.annotationNames;
import static nitpicker.kotlinpsi.syntax.Psi.m;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import nitpicker.kotlinpsi.input.ParsedSource;
import org.jetbrains.kotlin.psi.KtClassOrObject;
import org.jetbrains.kotlin.psi.KtDeclaration;
import org.jetbrains.kotlin.psi.KtFile;
import org.jetbrains.kotlin.psi.KtImportDirective;
import org.jetbrains.kotlin.psi.KtNamedFunction;
import org.jetbrains.kotlin.psi.KtProperty;

public final class FileClasses {
  private static final String EXTENSION = ".kt";

  private final Set<String> multifileFacades = new HashSet<>();

  public Map<String, Object> describe(ParsedSource source) {
    KtFile file = source.file();
    String packageName = file.getPackageFqName().asString();
    return m(
        "file",
        source.relative(),
        "package",
        packageName,
        "classes",
        classes(file, packageName.isEmpty() ? "" : packageName + "."),
        "imports",
        file.getImportDirectives().stream().map(FileClasses::imported).toList());
  }

  private List<String> classes(KtFile file, String prefix) {
    List<String> classes = new ArrayList<>();
    for (KtDeclaration declaration : file.getDeclarations()) {
      if (declaration instanceof KtClassOrObject type) {
        classes.add(prefix + type.getName());
      }
    }
    if (file.getDeclarations().stream().anyMatch(FileClasses::needsFacade)) {
      classes.add(prefix + codeClass(file));
      String facade = prefix + facadeName(file);
      if (isMultifile(file) && multifileFacades.add(facade)) {
        classes.add(facade);
      }
    }
    return classes;
  }

  private static boolean needsFacade(KtDeclaration declaration) {
    return declaration instanceof KtNamedFunction || declaration instanceof KtProperty;
  }

  private static String imported(KtImportDirective directive) {
    return directive.getImportedFqName().asString() + (directive.isAllUnder() ? ".*" : "");
  }

  public static String codeClass(KtFile file) {
    String facade = facadeName(file);
    return isMultifile(file) ? facade + "__" + defaultFacade(file.getName()) : facade;
  }

  private static boolean isMultifile(KtFile file) {
    return annotationNames(file).contains("JvmMultifileClass");
  }

  private static String facadeName(KtFile file) {
    return file.getAnnotationEntries().stream()
        .filter(entry -> "JvmName".equals(entry.getShortName().asString()))
        .filter(entry -> !entry.getValueArguments().isEmpty())
        .map(entry -> entry.getValueArguments().get(0).getArgumentExpression().getText())
        .map(name -> name.replace("\"", ""))
        .findFirst()
        .orElseGet(() -> defaultFacade(file.getName()));
  }

  private static String defaultFacade(String fileName) {
    StringBuilder name = new StringBuilder();
    for (int i = 0; i < fileName.length() - EXTENSION.length(); i++) {
      char character = fileName.charAt(i);
      name.append(Character.isJavaIdentifierPart(character) ? character : '_');
    }
    if (!name.isEmpty()) {
      name.setCharAt(0, Character.toUpperCase(name.charAt(0)));
    }
    return name + "Kt";
  }
}
