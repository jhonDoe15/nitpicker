'use strict';

const IN_PROCESS_OPTION = /(?:^|\s)--(?:experimental-)?test-isolation[=\s]+none(?:\s|$)/u;
const DEPENDENCY_SEGMENT = /[\\/]node_modules[\\/]/u;

module.exports = { IN_PROCESS_OPTION, DEPENDENCY_SEGMENT };
