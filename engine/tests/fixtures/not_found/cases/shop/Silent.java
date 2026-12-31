package shop;

import java.util.List;
import java.util.function.Consumer;
import kotlin.Lazy;
import org.slf4j.Logger;
import org.springframework.dao.DataAccessException;
import org.springframework.dao.EmptyResultDataAccessException;
import org.springframework.data.repository.CrudRepositoryExtensionsKt;
import org.springframework.jdbc.core.JdbcTemplate;

class Silent {
    private Tags tags;
    private Audits audits;
    private Files files;
    private Notes notes;
    private JdbcTemplate jdbc;
    private Logger log;

    void onlyLogged(Long id) {
        try {
            tags.deleteById(id);
        } catch (EmptyResultDataAccessException e) {
            log.warn("no tag {}", e.getMessage() + id);
        }
    }

    Long ignored(Long id) {
        try {
            tags.deleteById(id);
        } catch (EmptyResultDataAccessException e) {
        }
        return id;
    }

    void askedFirst(Long id) {
        if (!tags.existsById(id)) {
            throw new NotDeleted();
        }
        try {
            tags.deleteById(id);
        } catch (EmptyResultDataAccessException e) {
            throw new NotDeleted();
        }
    }

    void loadedFirst(Long id) {
        tags.findById(id).orElseThrow(NotDeleted::new);
        try {
            tags.deleteById(id);
        } catch (EmptyResultDataAccessException e) {
            throw new NotDeleted();
        }
    }

    void lookedUpFromKotlin(Long id) {
        if (CrudRepositoryExtensionsKt.findByIdOrNull(tags, id) == null) {
            throw new NotDeleted();
        }
        try {
            tags.deleteById(id);
        } catch (EmptyResultDataAccessException e) {
            throw new NotDeleted();
        }
    }

    void onlyPrinted(Long id) {
        try {
            tags.deleteById(id);
        } catch (EmptyResultDataAccessException e) {
            System.out.println("no tag " + id);
        }
    }

    void anotherStore(Long id) {
        try {
            notes.deleteById(id);
        } catch (EmptyResultDataAccessException e) {
            throw new NotDeleted();
        }
    }

    private Runnable check;

    void aMethodThatRunsWhatItWasGiven(Long id) {
        try {
            tags.deleteById(id);
            guard();
        } catch (EmptyResultDataAccessException e) {
            throw new NotDeleted();
        }
    }

    private void guard() {
        check.run();
    }

    void cleanedUp(Long id) {
        try {
            tags.deleteById(id);
        } catch (EmptyResultDataAccessException e) {
            log.warn("no tag {}", id);
        } finally {
            jdbc.queryForObject("select 1", Long.class);
        }
    }

    private Lazy<Logger> lazy;

    void loggedLazily(Long id) {
        try {
            tags.deleteById(id);
        } catch (EmptyResultDataAccessException e) {
            lazyLog().warn("no tag {}", id);
        }
    }

    private Logger lazyLog() {
        return lazy.getValue();
    }

    void onlyCleanedUp(Long id) {
        try {
            tags.deleteById(id);
        } catch (EmptyResultDataAccessException e) {
        } finally {
            jdbc.queryForObject("select 1", Long.class);
        }
    }

    void runsWhatItWasGiven(Long id, List<Long> others, Consumer<Long> each) {
        try {
            tags.deleteById(id);
            others.forEach(each);
        } catch (EmptyResultDataAccessException e) {
            throw new NotDeleted();
        }
    }

    void anotherCallCanRaiseIt(Long id) {
        try {
            jdbc.queryForObject("select id from tag", Long.class);
            tags.deleteById(id);
        } catch (EmptyResultDataAccessException e) {
            throw new NotDeleted();
        }
    }

    void aMethodThatCallsOn(Long id) {
        try {
            tags.deleteById(id);
            lookedUp();
        } catch (EmptyResultDataAccessException e) {
            throw new NotDeleted();
        }
    }

    private void lookedUp() {
        jdbc.queryForObject("select 1", Long.class);
    }

    void eachOfThem(Long id, List<Long> others) {
        try {
            tags.deleteById(id);
            others.forEach(other -> jdbc.queryForObject("select 1", Long.class));
        } catch (EmptyResultDataAccessException e) {
            throw new NotDeleted();
        }
    }

    void raisedHere(Long id, boolean wrong) {
        try {
            if (wrong) {
                throw new EmptyResultDataAccessException(1);
            }
            tags.deleteById(id);
        } catch (EmptyResultDataAccessException e) {
            throw new NotDeleted();
        }
    }

    void everyFailure(Long id) {
        try {
            tags.deleteById(id);
        } catch (DataAccessException e) {
            throw new NotDeleted();
        }
    }

    void deletedByTheProject(Long id) {
        try {
            audits.deleteById(id);
        } catch (EmptyResultDataAccessException e) {
            throw new NotDeleted();
        }
    }

    void notARepository(Long id) {
        try {
            files.deleteById(id);
        } catch (EmptyResultDataAccessException e) {
            throw new NotDeleted();
        }
    }
}

class Deletes {
    private Tags tags;

    void delete(Long id) {
        try {
            tags.deleteById(id);
            afterDelete(id);
        } catch (EmptyResultDataAccessException e) {
            throw new NotDeleted();
        }
    }

    void afterDelete(Long id) {}
}

class AuditedDeletes extends Deletes {
    private JdbcTemplate jdbc;

    @Override
    void afterDelete(Long id) {
        jdbc.queryForObject("select 1", Long.class);
    }
}
