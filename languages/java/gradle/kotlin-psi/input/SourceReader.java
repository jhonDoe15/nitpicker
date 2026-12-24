package nitpicker.kotlinpsi.input;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.jetbrains.kotlin.cli.FrontendConfigurationKeysKt;
import org.jetbrains.kotlin.cli.common.messages.MessageCollector;
import org.jetbrains.kotlin.cli.jvm.compiler.EnvironmentConfigFiles;
import org.jetbrains.kotlin.cli.jvm.compiler.KotlinCoreEnvironment;
import org.jetbrains.kotlin.com.intellij.openapi.Disposable;
import org.jetbrains.kotlin.com.intellij.psi.PsiErrorElement;
import org.jetbrains.kotlin.com.intellij.psi.PsiFileFactory;
import org.jetbrains.kotlin.com.intellij.psi.util.PsiTreeUtil;
import org.jetbrains.kotlin.compiler.plugin.CompilerPluginRegistrar;
import org.jetbrains.kotlin.config.CommonConfigurationKeys;
import org.jetbrains.kotlin.config.CompilerConfiguration;
import org.jetbrains.kotlin.idea.KotlinLanguage;
import org.jetbrains.kotlin.psi.KtFile;

public final class SourceReader {
  private static final String BYTE_ORDER_MARK = "\uFEFF";

  private final PsiFileFactory factory;
  private final String compiler;

  public SourceReader(Disposable disposable, String compiler) {
    this.compiler = compiler;
    this.factory = PsiFileFactory.getInstance(environment(disposable).getProject());
  }

  public List<ParsedSource> read(Options options) throws IOException {
    List<ParsedSource> sources = new ArrayList<>();
    for (Map.Entry<Path, Boolean> source : SourceFiles.of(options).entrySet()) {
      Path file = source.getKey();
      Path place = options.projectDir().relativize(file.toAbsolutePath().normalize());
      String relative = place.toString().replace('\\', '/');
      String text = normalized(new String(Files.readAllBytes(file), StandardCharsets.UTF_8));
      KtFile parsed = parsed(file.getFileName().toString(), text);
      ParsedSource read = new ParsedSource(parsed, text, relative, source.getValue());
      requireNoSyntaxError(read);
      sources.add(read);
    }
    return sources;
  }

  private static KotlinCoreEnvironment environment(Disposable disposable) {
    CompilerConfiguration configuration = new CompilerConfiguration();
    configuration.put(
        CommonConfigurationKeys.MESSAGE_COLLECTOR_KEY, MessageCollector.Companion.getNONE());
    FrontendConfigurationKeysKt.setExtensionsStorage(
        configuration, new CompilerPluginRegistrar.ExtensionStorage());
    return KotlinCoreEnvironment.createForProduction(
        disposable, configuration, EnvironmentConfigFiles.JVM_CONFIG_FILES);
  }

  private static String normalized(String raw) {
    String text = raw.startsWith(BYTE_ORDER_MARK) ? raw.substring(1) : raw;
    return text.replace("\r\n", "\n").replace('\r', '\n');
  }

  private void requireNoSyntaxError(ParsedSource source) {
    PsiErrorElement error = PsiTreeUtil.findChildOfType(source.file(), PsiErrorElement.class);
    if (error != null) {
      int offset = Math.min(error.getTextOffset(), source.text().length());
      long line = 1 + source.text().substring(0, offset).chars().filter(c -> c == '\n').count();
      throw new UnreadableSourceException(
          source.relative()
              + ":"
              + line
              + ": "
              + error.getErrorDescription()
              + ". "
              + advice(source.test()));
    }
  }

  public KtFile parsed(String name, String text) {
    return (KtFile) factory.createFileFromText(name, KotlinLanguage.INSTANCE, text);
  }

  private String advice(boolean test) {
    return test
        ? "This test source is not compiled by this step: either it is not valid Kotlin, or the"
            + " pinned Kotlin compiler "
            + compiler
            + " is too old to read it (bump kotlinCompiler in nitpicker.init.gradle)."
        : "The sources compile, so the pinned Kotlin compiler "
            + compiler
            + " is too old to read them: bump kotlinCompiler in nitpicker.init.gradle.";
  }
}
