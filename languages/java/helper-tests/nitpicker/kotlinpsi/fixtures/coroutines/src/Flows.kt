package shop

import kotlinx.coroutines.flow.*
import kotlinx.coroutines.flow

fun numbers() = flow { emit(1) }

fun events() = channelFlow { send(1) }
