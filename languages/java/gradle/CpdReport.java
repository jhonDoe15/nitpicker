import java.io.IOException;
import java.io.PrintStream;
import java.io.UncheckedIOException;
import java.io.Writer;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.nio.file.FileSystemLoopException;
import java.nio.file.FileVisitOption;
import java.nio.file.FileVisitResult;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.SimpleFileVisitor;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.EnumSet;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.concurrent.atomic.AtomicInteger;
import net.sourceforge.pmd.cpd.CPDConfiguration;
import net.sourceforge.pmd.cpd.CPDReport;
import net.sourceforge.pmd.cpd.CpdAnalysis;
import net.sourceforge.pmd.cpd.XMLRenderer;
import net.sourceforge.pmd.lang.Language;
import net.sourceforge.pmd.lang.LanguageRegistry;
import net.sourceforge.pmd.lang.TokenManager;
import net.sourceforge.pmd.lang.ast.LexException;
import net.sourceforge.pmd.lang.ast.impl.javacc.CharStream;
import net.sourceforge.pmd.lang.ast.impl.javacc.JavaccToken;
import net.sourceforge.pmd.lang.document.FileId;
import net.sourceforge.pmd.lang.document.TextDocument;
import net.sourceforge.pmd.lang.java.ast.InternalApiBridge;
import net.sourceforge.pmd.lang.java.ast.JavaTokenKinds;

public final class CpdReport {
  private static final String SKIPPED = "cpd-skipped.txt";
  private static final int EXIT_NOT_REPORTED = 1;
  private static final int EXIT_USAGE = 2;
  private static final int UNICODE_DIGITS = 4;
  private static final int MINIMUM_TOKENS = 100;
  private static final String CONST = "const";
  private static final Language JAVA = LanguageRegistry.CPD.getLanguageById("java");

  private CpdReport() {}

  public static void main(String[] args) throws IOException {
    System.exit(run(System.err, args));
  }

  static int run(PrintStream log, String... args) throws IOException {
    if (args.length == 0) {
      log.println("usage: CpdReport <report.xml> <source directory>...");
      return EXIT_USAGE;
    }
    Path report = Path.of(args[0]);
    Skipped skipped = new Skipped(log);
    AtomicInteger status = new AtomicInteger(EXIT_NOT_REPORTED);
    CPDConfiguration config = configuration();
    try (CpdAnalysis cpd = CpdAnalysis.create(config)) {
      for (Path file : sourceFiles(Arrays.copyOfRange(args, 1, args.length), skipped)) {
        addSource(cpd, file, skipped);
      }
      skipped.writeBeside(report);
      XMLRenderer renderer = new XMLRenderer(config.getSourceEncoding().name());
      cpd.performAnalysis(
          result -> {
            write(renderer, result, report);
            status.set(0);
          });
    }
    return status.get();
  }

  private static CPDConfiguration configuration() {
    CPDConfiguration config = new CPDConfiguration();
    config.setMinimumTileSize(MINIMUM_TOKENS);
    config.setIgnoreIdentifiers(true);
    config.setIgnoreLiterals(true);
    config.setFailOnError(false);
    config.setOnlyRecognizeLanguage(JAVA);
    return config;
  }

  private static void write(XMLRenderer renderer, CPDReport result, Path report) {
    try (Writer writer = Files.newBufferedWriter(report, Charset.defaultCharset())) {
      renderer.render(result, writer);
    } catch (IOException e) {
      throw new UncheckedIOException(e);
    }
  }

  private static List<Path> sourceFiles(String[] directories, Skipped skipped) throws IOException {
    List<Path> files = new ArrayList<>();
    Set<Path> seen = new HashSet<>();
    for (String directory : directories) {
      Files.walkFileTree(
          Path.of(directory),
          EnumSet.of(FileVisitOption.FOLLOW_LINKS),
          Integer.MAX_VALUE,
          new SimpleFileVisitor<>() {
            @Override
            public FileVisitResult visitFile(Path file, BasicFileAttributes attributes)
                throws IOException {
              boolean java = attributes.isRegularFile() && file.toString().endsWith(".java");
              if (java && seen.add(file.toRealPath())) {
                files.add(file);
              }
              return FileVisitResult.CONTINUE;
            }

            @Override
            public FileVisitResult visitFileFailed(Path file, IOException e) {
              String reason =
                  e instanceof FileSystemLoopException ? "symbolic link loop" : e.toString();
              skipped.add(file, reason);
              return FileVisitResult.CONTINUE;
            }
          });
    }
    files.sort(null);
    return files;
  }

  private static void addSource(CpdAnalysis cpd, Path file, Skipped skipped) {
    try {
      String text = new String(Files.readAllBytes(file), StandardCharsets.UTF_8);
      cpd.files().addSourceFile(FileId.fromPath(file), lexable(file, text, skipped.log));
    } catch (IOException | RuntimeException | StackOverflowError e) {
      skipped.add(file, e.toString());
    }
  }

  private static String lexable(Path file, String text, PrintStream log) throws IOException {
    FileId id = FileId.fromPath(file);
    try (TextDocument document = TextDocument.readOnlyString(text, id, JAVA.getDefaultVersion())) {
      StringBuilder safe = new StringBuilder(document.getText());
      try {
        withoutClassLiterals(document, safe);
      } catch (LexException e) {
        log.println("CPD reports the lexical error in " + file + ": " + e.getMessage());
      }
      return safe.toString();
    }
  }

  private static void withoutClassLiterals(TextDocument document, StringBuilder safe) {
    TokenManager<JavaccToken> tokens =
        JavaTokenKinds.newTokenManager(
            CharStream.create(document, InternalApiBridge.javaTokenDoc()));
    int previous = JavaTokenKinds.EOF;
    for (JavaccToken token = tokens.getNextToken(); !token.isEof(); token = tokens.getNextToken()) {
      if (token.kind == JavaTokenKinds.CLASS && previous == JavaTokenKinds.DOT) {
        overwrite(safe, token.getReportLocation().getRegionInFile().getStartOffset());
      }
      previous = token.kind;
    }
  }

  private static void overwrite(StringBuilder text, int start) {
    int end = start;
    for (int decoded = 0; decoded < CONST.length(); decoded++) {
      end = nextJavaChar(text, end);
    }
    text.replace(start, end, CONST + " ".repeat(Math.max(0, end - start - CONST.length())));
  }

  private static int nextJavaChar(StringBuilder text, int index) {
    if (text.charAt(index) != '\\') {
      return index + 1;
    }
    int hex = index + 1;
    while (text.charAt(hex) == 'u') {
      hex++;
    }
    return hex + UNICODE_DIGITS;
  }

  private static final class Skipped {
    private final PrintStream log;
    private final List<String> lines = new ArrayList<>();

    Skipped(PrintStream log) {
      this.log = log;
    }

    void add(Path file, String reason) {
      String line = file + ": " + reason;
      log.println("CPD skipped " + line);
      lines.add(line);
    }

    void writeBeside(Path report) throws IOException {
      if (!lines.isEmpty()) {
        Files.write(report.resolveSibling(SKIPPED), lines, StandardCharsets.UTF_8);
      }
    }
  }
}
