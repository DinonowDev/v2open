package app.v2open.core

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Same cases as the Mac's `v2openShouldPromptUpdate` checks in `SwiftTests.swift`. */
class UpdatePromptTest {
    private val current = AppUpdate.parse("1.6.0", 14)
    private val next = AppUpdate.parse("1.7.0", 15)

    @Test fun newerReleasePrompts() = assertTrue(AppUpdate.shouldPrompt(next, current, skipped = "", snoozed = false))
    @Test fun sameVersionDoesNotPrompt() = assertFalse(AppUpdate.shouldPrompt(current, current, skipped = "", snoozed = false))
    @Test fun remindLaterHidesItForThisRun() = assertFalse(AppUpdate.shouldPrompt(next, current, skipped = "", snoozed = true))
    @Test fun skippedVersionDoesNotPrompt() = assertFalse(AppUpdate.shouldPrompt(next, current, skipped = next.display, snoozed = false))
    @Test fun releaseAfterSkippedOnePromptsAgain() =
        assertTrue(AppUpdate.shouldPrompt(AppUpdate.parse("1.7.1", 16), current, skipped = next.display, snoozed = false))
}
