package fr.arthurp.messagerie

import android.content.ContentResolver
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.graphics.ColorSpace
import android.graphics.ImageDecoder
import android.graphics.Matrix
import android.graphics.drawable.AnimatedImageDrawable
import android.graphics.drawable.Drawable
import android.net.Uri
import android.os.Build
import android.util.Base64
import androidx.annotation.RequiresApi
import android.graphics.Canvas
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.ui.semantics.error
import androidx.core.graphics.createBitmap
import androidx.core.graphics.scale
import androidx.exifinterface.media.ExifInterface
import java.io.ByteArrayOutputStream
import java.io.FileNotFoundException
import java.io.IOException
import java.io.InputStream
import java.nio.ByteBuffer
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/** Nos photos font 2 560 pixels de côté au plus : au-delà, une app trafiquée veut remplir la mémoire. */
const val MOST_PIXELS = 24_000_000L

/** Une image animée garde plusieurs images entières en mémoire. Au-delà, elle ne bouge pas. */
private const val MOST_MOVING_PIXELS = 2_100_000L

/** Le côté le plus long d'une photo envoyée. */
const val LARGEST_SIDE = 2_560
private const val QUALITY = 85

/** Quelques couleurs floues, le temps que l'image arrive. */
private const val PREVIEW_SIDE = 24
private const val PREVIEW_QUALITY = 60
private const val LARGEST_PREVIEW_SIDE = 64

/** D'où lire une image, plusieurs fois s'il le faut. */
class ImageSource(val open: () -> InputStream, private val decoder: () -> ImageDecoder.Source) {
    @RequiresApi(Build.VERSION_CODES.P)
    fun forDecoder(): ImageDecoder.Source = decoder()

    companion object {
        fun of(resolver: ContentResolver, uri: Uri) = ImageSource(
            { resolver.openInputStream(uri) ?: throw FileNotFoundException() },
            { if (Build.VERSION.SDK_INT >= 28) ImageDecoder.createSource(resolver, uri) else error("trop ancien") },
        )

        fun of(bytes: ByteArray) = ImageSource(
            { bytes.inputStream() },
            { if (Build.VERSION.SDK_INT >= 28) ImageDecoder.createSource(ByteBuffer.wrap(bytes)) else error("trop ancien") },
        )
    }
}

private class TooLarge : IOException()

/**
 * L'image à l'endroit, de `side` pixels de côté au plus. `null` si ce téléphone ne sait pas la
 * lire, ou si elle a plus de `most` pixels.
 */
fun decode(source: ImageSource, side: Int, most: Long = Long.MAX_VALUE): Bitmap? = safely {
    if (Build.VERSION.SDK_INT >= 28) {
        ImageDecoder.decodeBitmap(source.forDecoder()) { decoder, info, _ ->
            val (width, height) = info.size.width to info.size.height
            if (width.toLong() * height > most) throw TooLarge()
            val scale = side.toFloat() / max(width, height)
            if (scale < 1) decoder.setTargetSize(scaled(width, scale), scaled(height, scale))
            // Sinon, on ne pourrait pas la redessiner.
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
            decoder.setTargetColorSpace(ColorSpace.get(ColorSpace.Named.SRGB))
        }
    } else {
        decodeOld(source, side, most)
    }
}

private fun decodeOld(source: ImageSource, side: Int, most: Long): Bitmap? {
    val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    source.open().use { BitmapFactory.decodeStream(it, null, options) }
    val (width, height) = options.outWidth to options.outHeight
    if (width <= 0 || height <= 0 || width.toLong() * height > most) return null
    options.inJustDecodeBounds = false
    options.inSampleSize = 1
    while (max(width, height) / (options.inSampleSize * 2) >= side) options.inSampleSize *= 2
    val found = source.open().use { BitmapFactory.decodeStream(it, null, options) } ?: return null
    val turned = source.open().use(::ExifInterface)
    val scale = min(1f, side.toFloat() / max(found.width, found.height))
    val upright = Matrix().apply {
        if (turned.isFlipped) postScale(-1f, 1f)
        postRotate(turned.rotationDegrees.toFloat())
        postScale(scale, scale)
    }
    return Bitmap.createBitmap(found, 0, 0, found.width, found.height, upright, true)
}

/** Une image animée, à lancer. `null` si ce téléphone n'en montre que la première image. */
fun decodeMoving(source: ImageSource): Drawable? = safely {
    if (Build.VERSION.SDK_INT < 28) return@safely null
    ImageDecoder.decodeDrawable(source.forDecoder()) { _, info, _ ->
        if (info.size.width.toLong() * info.size.height > MOST_MOVING_PIXELS) throw TooLarge()
    } as? AnimatedImageDrawable
}

/** Une image abîmée ou trop grande ne doit pas fermer l'app. */
private fun <T> safely(work: () -> T?): T? = try {
    work()
} catch (_: Exception) {
    null
} catch (_: OutOfMemoryError) {
    null
}

/** Redessinée : ce que l'appareil y avait noté, comme le lieu, n'y est plus. */
fun Bitmap.jpeg(quality: Int = QUALITY): ByteArray {
    val drawn = createBitmap(width, height)
    // Un JPEG n'est jamais transparent : sans fond, il serait noir.
    drawn.eraseColor(Color.WHITE)
    Canvas(drawn).drawBitmap(this, 0f, 0f, null)
    return ByteArrayOutputStream().use {
        check(drawn.compress(Bitmap.CompressFormat.JPEG, quality, it))
        it.toByteArray()
    }
}

/** De `side` pixels de côté au plus. */
fun Bitmap.shrunk(side: Int): Bitmap {
    var image = this
    // Par moitiés : d'un seul coup, on ne garderait que quelques points.
    while (max(image.width, image.height) > side) {
        val scale = max(0.5f, side.toFloat() / max(image.width, image.height))
        image = image.scale(scaled(image.width, scale), scaled(image.height, scale))
    }
    return image
}

fun Bitmap.preview(): String =
    Base64.encodeToString(shrunk(PREVIEW_SIDE).jpeg(PREVIEW_QUALITY), Base64.URL_SAFE or Base64.NO_WRAP or Base64.NO_PADDING)

/** L'aperçu reçu. `null` s'il est piégé ou abîmé. */
fun previewOf(preview: String): Bitmap? = safely {
    val bytes = Base64.decode(preview, Base64.URL_SAFE)
    val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
    val small = options.outMimeType == "image/jpeg" && max(options.outWidth, options.outHeight) <= LARGEST_PREVIEW_SIDE
    if (small) BitmapFactory.decodeByteArray(bytes, 0, bytes.size) else null
}

private fun scaled(length: Int, scale: Float) = max(1, (length * scale).roundToInt())
