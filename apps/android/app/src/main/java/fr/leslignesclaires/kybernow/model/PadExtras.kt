package fr.leslignesclaires.kybernow.model

import android.graphics.Color
import android.hardware.BatteryState
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.hardware.lights.Light
import android.hardware.lights.LightState
import android.hardware.lights.LightsManager
import android.hardware.lights.LightsRequest
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.view.InputDevice
import androidx.annotation.RequiresApi
import kotlin.math.roundToInt

/**
 * Une manette au-delà de ses touches (docs/dualsense.md), pour les jeux de l'ordinateur : gyroscope et accéléromètre
 * vers lui, couleur de la barre lumineuse en retour. Android 12 et après ; rien avant. Android n'ouvre aux apps ni les
 * gâchettes adaptatives, ni les voyants un par un, et fait du pavé tactile une souris à part.
 *
 * Tout se passe sur un fil à lui : une écriture en Bluetooth peut prendre des dizaines de millisecondes, et les boutons
 * passent par le fil principal. Les capteurs ne sont allumés que quand l'ordinateur s'en sert ([wanted]) et que l'app
 * est devant ([awake]). La batterie est relue chaque minute : Android ne prévient pas quand elle change.
 */
class PadExtras(
    /** Une mesure : manette (appareil d'Android), gyroscope ou accéléromètre, trois axes, microsecondes. */
    private val measure: (deviceId: Int, gyro: Boolean, x: Float, y: Float, z: Float, us: Long) -> Unit,
    /** La batterie d'une manette ([follow]) : appareil d'Android, 0 à 100, en charge. */
    private val power: (deviceId: Int, percent: Int, charging: Boolean) -> Unit,
) {
    private val thread = HandlerThread("kybernow-capteurs").apply { start() }
    private val handler = Handler(thread.looper)
    private val sensors = HashMap<Int, Pair<SensorManager, SensorEventListener>>()
    private val sessions = HashMap<Int, LightsManager.LightsSession>()
    private val colors = LightOrders()
    private val wishes = SensorWishes()
    private val followed = HashSet<Int>()
    private val readPower = Runnable(::readPowers)

    /** Les mouvements de cette manette servent à l'ordinateur, ou ne servent plus. */
    fun wanted(deviceId: Int, on: Boolean) = sensors { wishes.want(deviceId, on) }

    /** L'app est devant, ou non : en arrière-plan ou sans le focus, aucun capteur ne reste allumé. */
    fun awake(on: Boolean) = sensors { wishes.awake = on }

    private fun sensors(change: () -> Unit) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return
        handler.post {
            change()
            val on = wishes.on()
            (sensors.keys - on).forEach(::silence)
            on.forEach(::listen)
        }
    }

    /** La batterie de cette manette intéresse l'ordinateur, jusqu'à [forget]. */
    fun follow(deviceId: Int) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return
        handler.post {
            followed += deviceId
            readPowers()
        }
    }

    private fun readPowers() {
        handler.removeCallbacks(readPower)
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S || followed.isEmpty()) return
        for (id in followed) {
            val b = runCatching { InputDevice.getDevice(id)?.batteryState }.getOrNull() ?: continue
            charge(b.isPresent, b.capacity, b.status)?.let { (percent, charging) -> power(id, percent, charging) }
        }
        handler.postDelayed(readPower, POWER_MS)
    }

    /** La couleur qu'un jeu demande (`0xRRGGBB`), ou [RELEASE] : la manette reprend la sienne. */
    fun light(deviceId: Int, color: Int) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return
        if (colors.put(deviceId, color)) handler.post(::writeLights)
    }

    /** Une manette partie. */
    fun forget(deviceId: Int) {
        handler.post {
            wishes.want(deviceId, false)
            followed -= deviceId
            silence(deviceId)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) sessions.remove(deviceId)?.let { runCatching { it.close() } }
        }
    }

    /** Fin de session : capteurs éteints, couleurs rendues, plus de fil. */
    fun close() {
        handler.post {
            handler.removeCallbacks(readPower)
            followed.clear()
            sensors.keys.toList().forEach(::silence)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) sessions.values.forEach { runCatching { it.close() } }
            sessions.clear()
        }
        thread.quitSafely()
    }

    @RequiresApi(Build.VERSION_CODES.S)
    private fun listen(deviceId: Int) {
        if (deviceId in sensors) return
        val manager = InputDevice.getDevice(deviceId)?.sensorManager ?: return
        val listener = object : SensorEventListener {
            override fun onSensorChanged(e: SensorEvent) {
                measure(deviceId, e.sensor.type == Sensor.TYPE_GYROSCOPE, e.values[0], e.values[1], e.values[2], e.timestamp / 1000)
            }

            override fun onAccuracyChanged(s: Sensor, accuracy: Int) = Unit
        }
        val found = listOf(Sensor.TYPE_ACCELEROMETER, Sensor.TYPE_GYROSCOPE).count { type ->
            manager.getDefaultSensor(type)?.let { manager.registerListener(listener, it, PERIOD_US, handler) } == true
        }
        if (found > 0) sensors[deviceId] = manager to listener
    }

    private fun silence(deviceId: Int) {
        sensors.remove(deviceId)?.let { (manager, listener) -> manager.unregisterListener(listener) }
    }

    private fun writeLights() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return
        for ((deviceId, color) in colors.take()) {
            if (color == RELEASE) {
                sessions.remove(deviceId)?.let { runCatching { it.close() } }
                continue
            }
            val manager = InputDevice.getDevice(deviceId)?.lightsManager ?: continue
            val bar = manager.lights.firstOrNull { it.hasRgbControl() } ?: continue
            runCatching {
                val session = sessions.getOrPut(deviceId) { manager.openSession() }
                session.requestLights(LightsRequest.Builder().addLight(bar, LightState.Builder().setColor(opaque(color)).build()).build())
            }
        }
    }

    companion object {
        const val RELEASE = -1

        /** 250 mesures par seconde, la cadence d'une DualSense par un câble. */
        private const val PERIOD_US = 4000
        private const val POWER_MS = 60_000L

        /** Batterie telle qu'Android la donne (`BatteryState`) : pour cent et charge, `null` si elle n'est pas connue. */
        fun charge(present: Boolean, capacity: Float, status: Int): Pair<Int, Boolean>? =
            if (!present || capacity.isNaN()) null
            else (capacity * 100).roundToInt().coerceIn(0, 100) to (status == BatteryState.STATUS_CHARGING || status == BatteryState.STATUS_FULL)

        /** Les capacités du protocole (`input::pad_extras::feature` du cœur). */
        const val MOTION = 1
        const val LIGHTBAR = 8
        const val BATTERY = 64

        fun opaque(rgb: Int): Int = Color.BLACK or (rgb and 0xFFFFFF)

        /** Ce que l'app peut faire passer d'une manette ; 0 : que ses touches. */
        fun features(motion: Boolean, light: Boolean): Int =
            ((if (motion) MOTION else 0) or (if (light) LIGHTBAR else 0)).let { if (it != 0) it or BATTERY else 0 }

        fun features(deviceId: Int): Int {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return 0
            val d = InputDevice.getDevice(deviceId) ?: return 0
            return runCatching {
                features(d.sensorManager.getDefaultSensor(Sensor.TYPE_GYROSCOPE) != null, d.lightsManager.lights.any(Light::hasRgbControl))
            }.getOrDefault(0)
        }
    }
}

/** Les manettes dont l'ordinateur veut les mouvements, et celles dont les capteurs sont allumés pour autant. */
class SensorWishes {
    private val wanted = LinkedHashSet<Int>()

    /** L'app est devant, avec le focus. */
    var awake = true

    fun want(deviceId: Int, on: Boolean) {
        if (on) wanted += deviceId else wanted -= deviceId
    }

    fun on(): Set<Int> = if (awake) wanted.toSet() else emptySet()
}

/** Les couleurs qui attendent d'être écrites : la dernière de chaque manette. */
class LightOrders {
    private val waiting = LinkedHashMap<Int, Int>()

    /** Vrai : rien n'attendait, il faut réveiller le fil qui écrit. */
    @Synchronized
    fun put(deviceId: Int, color: Int): Boolean {
        val idle = waiting.isEmpty()
        waiting[deviceId] = color
        return idle
    }

    @Synchronized
    fun take(): Map<Int, Int> = LinkedHashMap(waiting).also { waiting.clear() }
}
