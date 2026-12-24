package nitpicker.kotlinpsi.coroutines;

import static org.junit.jupiter.api.Assertions.assertEquals;

import nitpicker.kotlinpsi.input.SourceReader;
import nitpicker.kotlinpsi.json.Json;
import org.jetbrains.kotlin.com.intellij.openapi.Disposable;
import org.jetbrains.kotlin.com.intellij.openapi.util.Disposer;
import org.jetbrains.kotlin.psi.KtFile;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.CsvSource;

class CoroutineFactsTest {
  private final Disposable disposable = Disposer.newDisposable();

  @AfterEach
  void endTheParser() {
    Disposer.dispose(disposable);
  }

  private String facts(String body) {
    String text = "suspend fun load() { " + body + " }";
    KtFile file = new SourceReader(disposable, "").parsed("Load.kt", text);
    return Json.of(new CoroutineFacts(file, text).collect());
  }

  @ParameterizedTest
  @CsvSource(
      quoteCharacter = '|',
      delimiter = ';',
      value = {
        "|read(); scope.(made)() { write() }|;"
            + " |\"name\":\"read\",\"function\":\"load\",\"arguments\":0|",
        "withContext(Dispatchers.Default.(made)()) { write() };"
            + " |\"name\":\"withContext\",\"function\":\"load\",\"arguments\":2|",
        "scope.(made)().map { write() };"
            + " |\"name\":\"map\",\"function\":\"load\",\"qualifier\":\"scope.(made)()\",\"arguments\":1|"
      })
  void leavesTheCoroutineAtACallWithoutAName(String body, String onlyCall) {
    assertEquals("{\"calls\":[{\"line\":1," + onlyCall + "}],\"timeouts\":[]}", facts(body));
  }
}
