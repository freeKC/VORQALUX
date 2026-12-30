package com.vorqalux.sdk.essai

import android.app.Activity
import android.content.pm.ApplicationInfo
import android.os.Build
import android.os.Bundle
import android.os.Process
import android.system.Os
import android.system.OsConstants
import android.util.Log
import android.view.WindowManager
import android.widget.ScrollView
import android.widget.TextView
import java.io.File
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.concurrent.thread

/**
 * Joue [DeviceCheck] au lancement et écrit dans logcat, étiquette [TAG], et à l'écran. UN SEUL essai par
 * processus. Chaque ligne commence par le passage (compteur gardé dans l'application), la variante de l'APK
 * (`debug` ou `r8`), le début de l'empreinte de l'AAR essayé et le PID ; un passage a une ligne DEPART et une ligne
 * VERDICT. `tools/maven_central.py verdict JOURNAL` relit le tout.
 *
 * Sans argument : l'essai entier. `--es phase tuer` : réception partielle, puis processus tué net (pas de
 * VERDICT) ; `--es phase reprendre`, au lancement suivant : reprise dans un autre processus.
 */
class Principale : Activity() {
    private lateinit var text: TextView

    override fun onCreate(state: Bundle?) {
        super.onCreate(state)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        text = TextView(this).apply { setPadding(48, 96, 48, 48) }
        setContentView(ScrollView(this).apply { addView(text) })
        if (!started.compareAndSet(false, true)) {
            text.text = "Essai déjà lancé dans ce processus : rien de plus n'est joué. Voir logcat, $TAG."
            Log.w(TAG, "activite recreee dans le PID ${Process.myPid()} : aucun nouvel essai")
            return
        }
        val phase = intent.getStringExtra("phase") ?: "complet"
        val passages = getSharedPreferences("essai", MODE_PRIVATE)
        val passage = passages.getInt("passage", 0) + 1
        passages.edit().putInt("passage", passage).commit() // écrit avant tout : la phase tuer ne prévient pas
        val variant = if (applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0) "debug" else "r8"
        val prefix = "[passage $passage ; $variant ; aar ${AAR_SHA256.take(12)} ; pid ${Process.myPid()}]"
        val say = { line: String ->
            Log.i(TAG, "$prefix $line")
            runOnUiThread { text.append("$line\n\n") }
        }
        val over = AtomicBoolean()
        val verdict = { failure: String? ->
            if (over.compareAndSet(false, true)) {
                say(if (failure == null) "VERDICT PASS ($phase)" else "VERDICT ECHEC ($phase) : $failure")
            }
        }
        thread(isDaemon = true) {
            Thread.sleep(LIMIT_MS)
            verdict("delai de ${LIMIT_MS / 1000} s depasse")
        }
        thread {
            try {
                say(
                    "DEPART ($phase) ; ${Build.MANUFACTURER} ${Build.MODEL} ; Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT}) ; " +
                        "processus ${Os.uname().machine}, ${if (Process.is64Bit()) 64 else 32} bits ; ABI ${Build.SUPPORTED_ABIS.joinToString()} ; " +
                        "pages de ${Os.sysconf(OsConstants._SC_PAGESIZE)} octets",
                )
                val check = DeviceCheck(File(filesDir, "essai").apply { mkdirs() }, say)
                when (phase) {
                    "complet" -> check.run()
                    "tuer" -> check.interrupt {
                        say("PROCESSUS TUE : lancer la phase reprendre")
                        Process.killProcess(Process.myPid())
                        Thread.sleep(10_000)
                    }
                    "reprendre" -> check.resume()
                    else -> error("phase inconnue")
                }
                verdict(null)
            } catch (e: Throwable) { // UnsatisfiedLinkError compris
                Log.e(TAG, "$prefix echec", e)
                verdict(e.toString())
            }
        }
    }

    private companion object {
        const val TAG = "VQ-SDK-ESSAI"
        const val LIMIT_MS = 300_000L

        /** Par processus, non par activité : Android peut recréer celle-ci. */
        val started = AtomicBoolean()
    }
}
