package fr.arthurp.messagerie

import android.media.AudioDeviceInfo.TYPE_BLUETOOTH_SCO
import android.media.AudioDeviceInfo.TYPE_BUILTIN_EARPIECE
import android.media.AudioDeviceInfo.TYPE_BUILTIN_SPEAKER
import android.media.AudioDeviceInfo.TYPE_WIRED_HEADSET
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class CallSoundTest {
    private val phone = listOf(TYPE_BUILTIN_EARPIECE, TYPE_BUILTIN_SPEAKER)

    @Test
    fun a_call_goes_to_the_ear_and_a_video_call_out_loud() {
        assertEquals(TYPE_BUILTIN_EARPIECE, output(phone, choice = null, filmed = false))
        assertEquals(TYPE_BUILTIN_SPEAKER, output(phone, choice = null, filmed = true))
    }

    @Test
    fun a_headset_comes_first_even_for_a_video_call() {
        for (headset in listOf(TYPE_BLUETOOTH_SCO, TYPE_WIRED_HEADSET)) for (filmed in listOf(false, true)) {
            assertEquals(headset, output(phone + headset, choice = null, filmed))
        }
    }

    @Test
    fun the_person_has_the_last_word() {
        assertEquals(TYPE_BUILTIN_SPEAKER, output(phone + TYPE_WIRED_HEADSET, choice = true, filmed = false))
        assertEquals(TYPE_BUILTIN_EARPIECE, output(phone, choice = false, filmed = true))
    }

    @Test
    fun a_tablet_has_no_earpiece() {
        assertEquals(TYPE_BUILTIN_SPEAKER, output(listOf(TYPE_BUILTIN_SPEAKER), choice = false, filmed = false))
        assertNull(output(emptyList(), choice = null, filmed = false))
    }
}
