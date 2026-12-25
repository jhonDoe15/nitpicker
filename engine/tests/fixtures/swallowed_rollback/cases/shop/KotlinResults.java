package shop;

import kotlin.ResultKt;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

/** The bytecode the Kotlin compiler makes of {@code runCatching}, which it inlines, written as Java. */
@Service
public class KotlinResults {
    private static final Logger LOG = LoggerFactory.getLogger(KotlinResults.class);

    private final Catalog catalog;

    public KotlinResults(Catalog catalog) {
        this.catalog = catalog;
    }

    /** {@code runCatching { catalog.check(item) }}, and the result is only logged. */
    @Transactional
    public void loggedResult(Item item) {
        Object result;
        try {
            catalog.check(item); // reported
            result = "done";
        } catch (Throwable e) {
            result = ResultKt.createFailure(e);
        }
        LOG.info("checked", result);
    }

    /** {@code runCatching { catalog.check(item) }.getOrThrow()} */
    @Transactional
    public void resultThrownOn(Item item) {
        Object result;
        try {
            catalog.check(item);
            result = "done";
        } catch (Throwable e) {
            result = ResultKt.createFailure(e);
        }
        ResultKt.throwOnFailure(result);
    }
}
