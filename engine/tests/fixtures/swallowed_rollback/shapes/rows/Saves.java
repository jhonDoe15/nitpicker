package rows;

import java.util.List;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.dao.DataIntegrityViolationException;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

/** A `save` writes at once only when it inserts a row with an identity column; the rest waits for the commit. */
@Service
public class Saves {
    private static final Logger LOG = LoggerFactory.getLogger(Saves.class);

    private final Rows rows;
    private final Loader loader;

    public Saves(Rows rows, Loader loader) {
        this.rows = rows;
        this.loader = loader;
    }

    @Service
    static class Loader {
        private final Rows rows;

        Loader(Rows rows) {
            this.rows = rows;
        }

        List<Row> active() {
            return List.of(rows.findById(1L).orElseThrow());
        }

        Row toChanged(Long id, String code) {
            Row row = rows.findById(id).orElseThrow();
            row.setCode(code);
            return row;
        }
    }

    @Transactional
    public void newRow(String code) {
        Row row = new Row();
        row.setCode(code);
        try {
            rows.save(row); // reported
        } catch (DataIntegrityViolationException e) {
            LOG.warn("taken", e);
        }
    }

    @Transactional
    public void rowMadeWithoutAnId(String code) {
        try {
            rows.save(new Row(null, code)); // reported
        } catch (DataIntegrityViolationException e) {
            LOG.warn("taken", e);
        }
    }

    @Transactional
    public void rowMadeWithItsId(Long id, String code) {
        try {
            rows.save(new Row(id, code));
        } catch (DataIntegrityViolationException e) {
            LOG.warn("taken", e);
        }
    }

    @Transactional
    public void rowWithItsId(Long id, String code) {
        Row row = new Row();
        row.setId(id);
        row.setCode(code);
        try {
            rows.save(row);
        } catch (DataIntegrityViolationException e) {
            LOG.warn("taken", e);
        }
    }

    @Transactional
    public void loadedForAHelper(Long id, String code) {
        Row row = rows.findById(id).orElseThrow();
        row.setCode(code);
        keep(row);
    }

    private void keep(Row row) {
        try {
            rows.save(row);
        } catch (DataIntegrityViolationException e) {
            LOG.warn("taken", e);
        }
    }

    @Transactional
    public void loadedByAnotherBean(Long id, String code) {
        Row row = loader.toChanged(id, code);
        try {
            rows.save(row);
        } catch (DataIntegrityViolationException e) {
            LOG.warn("taken", e);
        }
    }

    @Transactional
    public void loadedList() {
        for (Row row : loader.active()) {
            try {
                rows.save(row);
            } catch (DataIntegrityViolationException e) {
                LOG.warn("taken", e);
            }
        }
    }
}
