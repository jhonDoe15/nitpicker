package p;

import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

public class CatchStatus {
    private static final Logger LOG = LoggerFactory.getLogger(CatchStatus.class);
    private Outcome status;
    private Outcome lastResult;
    private Ledger ledger;
    private InputStream source;

    enum Outcome { SUCCESS, FAILED, ERROR }

    void marksOwnStatus() {
        try {
            ledger.replicate();
        } catch (IOException e) {
            LOG.warn("replica lagged", e);
            status = Outcome.FAILED;
        }
    }

    void marksJobState(Job job) {
        try {
            ledger.replicate();
        } catch (IOException e) {
            LOG.warn("replica lagged", e);
            job.syncState = Outcome.ERROR;
        }
    }

    void setsStatus(Job job) {
        try {
            ledger.replicate();
        } catch (IOException e) {
            LOG.warn("replica lagged", e);
            job.setSyncStatus(Outcome.FAILED);
        }
    }

    InputStream opensMissing(String name) {
        try {
            return new FileInputStream(name);
        } catch (FileNotFoundException e) {
            return null;
        }
    }

    void marksSuccess() {
        try {
            ledger.replicate();
        } catch (IOException e) { // reported: the failure reads as success
            LOG.warn("replica lagged", e);
            status = Outcome.SUCCESS;
        }
    }

    void clearsStatus() {
        try {
            ledger.replicate();
        } catch (IOException e) { // reported
            LOG.warn("replica lagged", e);
            status = null;
        }
    }

    void marksLocalStatus() {
        Outcome status = Outcome.SUCCESS;
        try {
            ledger.replicate();
        } catch (IOException e) { // reported: nobody sees the local
            LOG.warn("replica lagged", e);
            status = Outcome.FAILED;
        }
    }

    void marksAnotherField() {
        try {
            ledger.replicate();
        } catch (IOException e) { // reported
            LOG.warn("replica lagged", e);
            lastResult = Outcome.FAILED;
        }
    }

    void createsOutput(String name) {
        try {
            ledger.attach(new FileOutputStream(name));
        } catch (FileNotFoundException e) { // reported: the file could not be created
            LOG.warn("no report", e);
        }
    }

    void readsRequiredConfig(String name) {
        try {
            source = new FileInputStream(name);
            ledger.load(source);
            ledger.apply();
        } catch (FileNotFoundException e) { // reported: the configuration was never applied
            LOG.warn("no configuration", e);
        }
    }

    void createsOutputResource(String name) {
        try (FileOutputStream out = new FileOutputStream(name)) {
            ledger.attach(out);
        } catch (FileNotFoundException e) { // reported: the file could not be created
            LOG.warn("no report", e);
        } catch (IOException e) {
            throw new IllegalStateException(e);
        }
    }

    static class Job {
        Outcome syncState;

        void setSyncStatus(Outcome outcome) {}
    }

    interface Ledger {
        void replicate() throws IOException;
        void attach(Object sink);
        void load(InputStream in);
        void apply();
    }
}
