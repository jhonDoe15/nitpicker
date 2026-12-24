'use strict';

module.exports = {
  IN_PROCESS_OPTION: /(?:^|\s)--(?:experimental-)?test-isolation[=\s]+none(?:\s|$)/u,
  DEPENDENCY_SEGMENT: /[\\/]node_modules[\\/]/u,
};
