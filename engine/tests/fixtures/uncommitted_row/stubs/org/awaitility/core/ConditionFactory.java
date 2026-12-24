package org.awaitility.core;

import java.util.concurrent.Callable;

public interface ConditionFactory {
    void until(Callable<Boolean> condition);
}
