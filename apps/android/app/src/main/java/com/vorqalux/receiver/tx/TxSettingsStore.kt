package com.vorqalux.receiver.tx

import android.content.Context
import androidx.core.content.edit

/** Réglages d'émission du mode avancé, gardés dans les préférences privées de l'application. */
class TxSettingsStore(context: Context) {
    private val prefs = context.applicationContext.getSharedPreferences("vq_tx_settings", Context.MODE_PRIVATE)

    fun load(): TxSettings {
        val d = TxSettings()
        return TxSettings(
            program = prefs.getString("program", d.program) ?: d.program,
            code = prefs.getInt("code", d.code),
            cell = prefs.getInt("cell", d.cell),
            module = prefs.getInt("module", -1).takeIf { it > 0 },
            stateMs = prefs.getFloat("state_ms", d.stateMs.toFloat()).toDouble(),
            looped = prefs.getBoolean("looped", d.looped),
            epsilon = prefs.getFloat("epsilon", d.epsilon.toFloat()).toDouble(),
            renderThreads = prefs.getInt("render_threads", d.renderThreads),
            initialCounter = prefs.getLong("initial_counter", -1L).takeIf { it >= 0 },
            marginPx = prefs.getInt("margin_px", d.marginPx),
            allowScaled = prefs.getBoolean("allow_scaled", d.allowScaled),
            fullScreen = prefs.getBoolean("full_screen", d.fullScreen),
            portrait = prefs.getBoolean("portrait", d.portrait),
        )
    }

    fun save(s: TxSettings) {
        prefs.edit {
            putString("program", s.program)
            putInt("code", s.code)
            putInt("cell", s.cell)
            putInt("module", s.module ?: -1)
            putFloat("state_ms", s.stateMs.toFloat())
            putBoolean("looped", s.looped)
            putFloat("epsilon", s.epsilon.toFloat())
            putInt("render_threads", s.renderThreads)
            putLong("initial_counter", s.initialCounter ?: -1L)
            putInt("margin_px", s.marginPx)
            putBoolean("allow_scaled", s.allowScaled)
            putBoolean("full_screen", s.fullScreen)
            putBoolean("portrait", s.portrait)
        }
    }

    /**
     * Retour aux défauts ([TxSettings], programme [TxSettings.DEFAULT_PROGRAM]). Les réglages
     * enregistrés ne sont jamais migrés : un programme enregistré reste émis par l'écran technique
     * jusqu'à ce retour aux défauts.
     */
    fun reset() = prefs.edit { clear() }
}
