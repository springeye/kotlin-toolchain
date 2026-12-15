package com.example.fixture

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlin.test.fail

class AdderTest {
    @Test
    fun addReturnsSum() {
        assertEquals(5, add(2, 3))
    }

    @Test
    fun addWithNegative() {
        assertEquals(-1, add(2, -3))
    }

    @Test
    fun intentionallyFailing() {
        fail("此用例故意失败，用于采集失败输出样本")
    }

    @Test
    fun assertionFailure() {
        assertTrue(1 == 2, "expected true but was false")
    }
}
