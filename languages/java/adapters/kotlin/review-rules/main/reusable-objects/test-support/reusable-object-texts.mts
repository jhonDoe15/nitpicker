export const REUSABLE_OBJECT_MESSAGE =
  'Build this once and reuse it: once built it is safe to share between threads, and building it costs far more than using it. Keep it in a static final constant, a final field set in the constructor, or a @Bean.';

export const STORING_CALLS = ['put', 'putIfAbsent', 'set'];
