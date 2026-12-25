import { describeBodyCases } from '../body-cases/test-support/body-cases.mts';
import type { Check, Ruled } from '../typed/typed-scan.mts';
import { pairSplits as untypedPairSplits } from './pair-splits.mts';

const pairSplits: Check<Ruled> = untypedPairSplits;

describeBodyCases({
  title: 'pairSplits',
  check: pairSplits,
  header: `fun parse(text: String) {`,
  reports: [
    ['the second part of a split on a colon', '    val value = text.split(":")[1]'],
    ['the second part of a split on an equals sign', '    val value = text.split("=")[1].trim()'],
    ['a character separator', "    val value = text.split(':')[1]"],
    ['a two-name destructuring', '    val (key, value) = text.split(":")'],
    ['a destructuring with an unused name', '    val (_, value) = text.split("=")'],
    ['a destructuring of a trimmed receiver', '    val (key, value) = text.trim().split("=")'],
    ['two parts of coordinates', '    val (group, name) = coordinates.split(":")'],
    ['coordinates split on an equals sign', '    val value = coordinates.split("=")[1]'],
    ['a name that only starts like coordinates', '    val value = coordinateLine.split(":")[1]'],
  ],
  clean: [
    ['a limit', '    val (key, value) = text.split(":", limit = 2)'],
    ['a positional limit', '    val value = text.split(":", 2)[1]'],
    ['the first part', '    val key = text.split(":")[0]'],
    ['a three-name destructuring', '    val (a, b, c) = text.split(":")'],
    ['other separators', '    val (a, b) = text.split("/")'],
    ['a clock text', '    val (hours, minutes) = text.split(":")'],
    ['a time receiver', '    val value = startTime.split(":")[1]'],
    ['one part of coordinates', '    val artifact = library.coordinates.split(":")[1]'],
    ['one part of returned coordinates', '    val artifact = getCoordinates().split(":")[1]'],
    ['one part of a gav', "    val artifact = gav.split(':')[1]"],
    ['a chained call', '    val (a, b) = text.split(":").map { it.trim() }'],
    ['substringAfter', '    val value = text.substringAfter(":")'],
    ['a string literal', '    val s = "text.split(\\":\\")[1]"'],
    ['a comment', '    // val value = text.split(":")[1]'],
  ],
});
