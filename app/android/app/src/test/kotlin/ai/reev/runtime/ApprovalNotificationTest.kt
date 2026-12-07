package ai.reev.runtime

import android.app.Notification
import android.content.Context
import androidx.test.core.app.ApplicationProvider
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf

/**
 * The approval notification's Allow and Deny buttons, which had nowhere to be tested before this source set.
 *
 * What this covers: the button -> Intent mapping. Each button carries ACTION_ANSWER with the request id and the
 * option id the host published, and the two buttons do not share a PendingIntent - a shared one answers whichever
 * was built last, which is a decision nobody made. What it does NOT cover: the tap reaching the hub and the
 * interaction resolving. That is the hub contract and it is asserted in Rust (hub_e2e).
 */
@RunWith(RobolectricTestRunner::class)
class ApprovalNotificationTest {
    private val ctx: Context get() = ApplicationProvider.getApplicationContext()

    private fun intentsFor(n: Notification): List<android.content.Intent> =
        n.actions.orEmpty().map { a -> shadowOf(a.actionIntent).savedIntent }

    @Test
    fun allow_and_deny_carry_the_hosts_own_option_ids() {
        ReevNotifier.approval(
            ctx, 7, "Approval needed", "project X", "req-1",
            listOf("Allow" to "allow_once", "Deny" to "deny")
        )
        val posted = shadowOf(ctx.getSystemService(android.app.NotificationManager::class.java)).allNotifications.single()
        val intents = intentsFor(posted)
        assertEquals("two buttons", 2, intents.size)
        assertEquals(listOf("allow_once", "deny"), intents.map { it.getStringExtra(ReevRuntimeService.EXTRA_OPTION_ID) })
        intents.forEach {
            assertEquals(ReevRuntimeService.ACTION_ANSWER, it.action)
            assertEquals("req-1", it.getStringExtra(ReevRuntimeService.EXTRA_REQUEST_ID))
        }
    }

    @Test
    fun the_two_buttons_do_not_share_one_pending_intent() {
        ReevNotifier.approval(
            ctx, 8, "Approval needed", "project X", "req-2",
            listOf("Allow" to "allow_once", "Deny" to "deny")
        )
        val posted = shadowOf(ctx.getSystemService(android.app.NotificationManager::class.java)).allNotifications.single()
        val saved = posted.actions.orEmpty().map { it.actionIntent }
        assertEquals(2, saved.size)
        assertNotEquals("a shared PendingIntent answers whichever was built last", saved[0], saved[1])
        assertEquals("allow_once", shadowOf(saved[0]).savedIntent.getStringExtra(ReevRuntimeService.EXTRA_OPTION_ID))
        assertEquals("deny", shadowOf(saved[1]).savedIntent.getStringExtra(ReevRuntimeService.EXTRA_OPTION_ID))
    }

    @Test
    fun a_request_with_no_option_pair_keeps_the_open_the_app_notification() {
        ReevNotifier.approval(ctx, 9, "Approval needed", "project X")
        val posted = shadowOf(ctx.getSystemService(android.app.NotificationManager::class.java)).allNotifications.single()
        assertEquals("no buttons without a published option pair", 0, posted.actions.orEmpty().size)
        assertNotNull(posted.contentIntent)
    }
}
