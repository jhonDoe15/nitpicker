package org.springframework.beans.factory;

public interface BeanFactory {
    <T> T getBean(Class<T> type);
}
