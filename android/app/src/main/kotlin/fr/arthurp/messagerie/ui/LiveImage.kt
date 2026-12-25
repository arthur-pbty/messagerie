package fr.arthurp.messagerie.ui

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.viewinterop.AndroidView
import fr.arthurp.messagerie.Live
import org.webrtc.EglBase
import org.webrtc.RendererCommon.ScalingType
import org.webrtc.SurfaceViewRenderer

@Composable
fun LiveImage(
    egl: EglBase,
    live: Live,
    name: String,
    modifier: Modifier = Modifier,
    mirrored: Boolean = false,
    /** Au-dessus d'une autre image. */
    above: Boolean = false,
    /** Remplit sa place, quitte à perdre les bords. */
    fills: Boolean = false,
) = AndroidView(
    factory = { context ->
        SurfaceViewRenderer(context).apply {
            init(egl.eglBaseContext, null)
            setScalingType(if (fills) ScalingType.SCALE_ASPECT_FILL else ScalingType.SCALE_ASPECT_FIT)
            if (above) setZOrderMediaOverlay(true)
            live.showOn(this)
        }
    },
    modifier = modifier.semantics { contentDescription = name },
    update = { it.setMirror(mirrored) },
    onRelease = {
        live.leave(it)
        it.release()
    },
)
