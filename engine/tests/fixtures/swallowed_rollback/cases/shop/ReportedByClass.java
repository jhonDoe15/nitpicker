package shop;

import java.util.ArrayList;
import java.util.List;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

/** The annotation on the class covers its public methods. */
@Service
@Transactional
public class ReportedByClass {
    private static final Logger LOG = LoggerFactory.getLogger(ReportedByClass.class);

    private final Catalog catalog;

    public ReportedByClass(Catalog catalog) {
        this.catalog = catalog;
    }

    public List<String> errorsInTheAnswer(List<Item> batch) {
        List<String> errors = new ArrayList<>();
        for (Item item : batch) {
            try {
                catalog.check(item); // reported
            } catch (InvalidItem e) {
                errors.add(item.getCode());
            }
        }
        LOG.info("{} items left out", errors.size());
        return errors;
    }

    public void cleanedUpAndIgnored(Item item) {
        try {
            catalog.check(item); // reported
        } catch (InvalidItem ignored) {
        } finally {
            LOG.info("checked {}", item.getCode());
        }
    }
}
