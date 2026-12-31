package shop;

import org.slf4j.Logger;
import org.springframework.dao.EmptyResultDataAccessException;

class Reported {
    private Tags tags;
    private Products products;
    private Labels labels;
    private Logger log;
    private boolean missing;

    Long rethrown(Long id) {
        try {
            tags.deleteById(id); // reported
        } catch (EmptyResultDataAccessException e) {
            throw new NotDeleted();
        }
        return id;
    }

    void plainRepository(Integer id) {
        try {
            products.deleteById(id); // reported
        } catch (EmptyResultDataAccessException e) {
            throw new NotDeleted();
        }
    }

    String returned(Long id) {
        try {
            tags.deleteById(id); // reported
            return "deleted";
        } catch (EmptyResultDataAccessException e) {
            return "missing";
        }
    }

    String fallsToAnotherAnswer(Long id) {
        try {
            tags.deleteById(id); // reported
            return "deleted";
        } catch (EmptyResultDataAccessException e) {
            log.warn("no tag {}", id);
        }
        return "missing";
    }

    void remembered(Long id) {
        try {
            tags.deleteById(id); // reported
        } catch (EmptyResultDataAccessException e) {
            missing = true;
        }
    }

    void oneOfTwo(Long id) {
        try {
            tags.deleteById(id); // reported
        } catch (EmptyResultDataAccessException | IllegalArgumentException e) {
            throw new NotDeleted();
        }
    }

    void withGettersAndLogs(Tag tag) {
        try {
            log.warn("deleting {}", "tag " + tag.getId());
            tags.deleteById(tag.getId()); // reported
        } catch (EmptyResultDataAccessException e) {
            throw new NotDeleted();
        }
    }

    void redeclared(Long id) {
        try {
            labels.deleteById(id); // reported
        } catch (EmptyResultDataAccessException e) {
            throw new NotDeleted();
        }
    }

    void chosenByACondition(Long id, boolean quiet) {
        try {
            tags.deleteById(id); // reported
        } catch (EmptyResultDataAccessException e) {
            log.warn(quiet ? "no tag" : "no tag {}", id);
            throw new NotDeleted();
        }
    }
}
