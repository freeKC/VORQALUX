package com.vorqalux.receiver.start

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.vorqalux.receiver.MainActivity
import com.vorqalux.receiver.tx.SendActivity
import com.vorqalux.receiver.tx.TxCadence
import com.vorqalux.receiver.tx.TxSettings
import com.vorqalux.receiver.tx.TxSettingsStore

/**
 * Accueil de l'application : deux actions, « Envoyer » (émission par l'écran, nouvelle) et
 * « Recevoir » (le récepteur existant, [MainActivity], inchangé), et l'entrée « Mode avancé »
 * (réglages scientifiques de l'émission ; ceux de la réception restent dans le récepteur).
 */
class HomeActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
        )
        val startAdvanced = intent?.getBooleanExtra(EXTRA_ADVANCED, false) == true
        setContent {
            VqBrandTheme {
                Surface(Modifier.fillMaxSize(), color = VqBrand.DeepSpace) {
                    var advanced by rememberSaveable { mutableStateOf(startAdvanced) }
                    BackHandler(enabled = advanced && !startAdvanced) { advanced = false }
                    if (advanced) {
                        AdvancedScreen(
                            onBack = { if (startAdvanced) finish() else advanced = false },
                            openReceiver = { startActivity(Intent(this, MainActivity::class.java)) },
                        )
                    } else {
                        HomeScreen(
                            send = { startActivity(Intent(this, SendActivity::class.java)) },
                            receive = { startActivity(Intent(this, MainActivity::class.java)) },
                            advanced = { advanced = true },
                        )
                    }
                }
            }
        }
    }

    companion object {
        /** Ouvre directement le mode avancé (depuis l'écran d'envoi). */
        const val EXTRA_ADVANCED = "vq_mode_avance"
    }
}

@Composable
private fun HomeScreen(send: () -> Unit, receive: () -> Unit, advanced: () -> Unit) {
    Column(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .verticalScroll(rememberScrollState())
            .padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Spacer(Modifier.height(32.dp))
        Text("VORQALUX", style = MaterialTheme.typography.displaySmall, fontWeight = FontWeight.Bold, color = VqBrand.LightSurface)
        Text("Data travels as light.", style = MaterialTheme.typography.titleMedium, color = VqBrand.PhotonBlue)
        Spacer(Modifier.height(24.dp))
        val col = Modifier.widthIn(max = 420.dp).fillMaxWidth()
        Button(onClick = send, modifier = col.height(72.dp)) {
            Text("Envoyer", style = MaterialTheme.typography.titleLarge)
        }
        Text(
            "Montrer un fichier à une caméra par l'écran de ce téléphone.",
            style = MaterialTheme.typography.bodySmall,
            color = VqBrand.MutedDark,
            textAlign = TextAlign.Center,
        )
        Button(
            onClick = receive,
            modifier = col.height(72.dp),
            colors = ButtonDefaults.buttonColors(containerColor = VqBrand.Spectrum, contentColor = VqBrand.DeepSpace),
        ) {
            Text("Recevoir", style = MaterialTheme.typography.titleLarge)
        }
        Text(
            "Lire avec la caméra un fichier montré par un autre écran.",
            style = MaterialTheme.typography.bodySmall,
            color = VqBrand.MutedDark,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(8.dp))
        TextButton(onClick = advanced) { Text("Mode avancé", color = VqBrand.MutedDark) }
        Spacer(Modifier.height(16.dp))
        Text(
            "Hors ligne : aucune permission réseau, aucun canal retour. L'émetteur ne sait jamais ce " +
                "qu'un récepteur a reçu.",
            style = MaterialTheme.typography.bodySmall,
            color = VqBrand.MutedDark,
            textAlign = TextAlign.Center,
        )
    }
}

/** Mode avancé : réglages scientifiques de l'émission (gardés dans les préférences privées). */
@Composable
private fun AdvancedScreen(onBack: () -> Unit, openReceiver: () -> Unit) {
    val context = androidx.compose.ui.platform.LocalContext.current
    val store = remember { TxSettingsStore(context) }
    var s by remember { mutableStateOf(store.load()) }
    var program by remember { mutableStateOf(s.program) }
    var code by remember { mutableStateOf(s.code.toString()) }
    var cell by remember { mutableStateOf(s.cell.toString()) }
    var module by remember { mutableStateOf(s.module?.toString() ?: "") }
    var stateMs by remember { mutableStateOf(TxCadence.formatMs(s.stateMs).removeSuffix(" ms")) }
    var epsilon by remember { mutableStateOf(s.epsilon.toString()) }
    var threads by remember { mutableStateOf(s.renderThreads.toString()) }
    var counter by remember { mutableStateOf(s.initialCounter?.toString() ?: "") }
    var margin by remember { mutableStateOf(s.marginPx.toString()) }
    var looped by remember { mutableStateOf(s.looped) }
    var allowScaled by remember { mutableStateOf(s.allowScaled) }
    var fullScreen by remember { mutableStateOf(s.fullScreen) }
    var portrait by remember { mutableStateOf(s.portrait) }
    var message by remember { mutableStateOf<String?>(null) }

    fun build(): TxSettings? = runCatching {
        TxSettings(
            program = program.trim(),
            code = code.trim().toInt(),
            cell = cell.trim().toInt(),
            module = module.trim().ifEmpty { null }?.toInt(),
            stateMs = stateMs.trim().replace(',', '.').toDouble(),
            looped = looped,
            epsilon = epsilon.trim().replace(',', '.').toDouble(),
            renderThreads = threads.trim().toInt(),
            initialCounter = counter.trim().ifEmpty { null }?.toLong(),
            marginPx = margin.trim().toInt(),
            allowScaled = allowScaled,
            fullScreen = fullScreen,
            portrait = portrait,
        )
    }.getOrNull()

    Column(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            TextButton(onClick = onBack) { Text("‹ Retour") }
            Text("Mode avancé", style = MaterialTheme.typography.titleLarge)
        }
        BrandCard("Émission (profil rapide FF1 / FF1-H, EXPÉRIMENTAL)") {
            Text(
                "Défauts : émission de référence pour une webcam (programme ${TxSettings.REFERENCE_PROGRAM}, " +
                    "50 ms par état, module 20 demandé, en boucle, sous l'habillage, en paysage). Ce sont des " +
                    "valeurs de départ, non mesurées sur ce téléphone. Le module et au besoin le programme sont " +
                    "ajustés à la zone d'émission par la règle partagée ; l'écran Envoyer montre la trame prévue.",
                style = MaterialTheme.typography.bodySmall,
                color = VqBrand.MutedDark,
            )
            Field("Programme de types (vide : un seul type)", program) { program = it }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Field("Code (un type)", code, Modifier.weight(1f), KeyboardType.Number) { code = it }
                Field("Cellule px (un type)", cell, Modifier.weight(1f), KeyboardType.Number) { cell = it }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Field("Durée d'état (ms)", stateMs, Modifier.weight(1f), KeyboardType.Decimal) { stateMs = it }
                Field("Module px demandé (vide : 20)", module, Modifier.weight(1f), KeyboardType.Number) { module = it }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Field("ε", epsilon, Modifier.weight(1f), KeyboardType.Decimal) { epsilon = it }
                Field("Fils de rendu", threads, Modifier.weight(1f), KeyboardType.Number) { threads = it }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Field("Compteur initial (vide : hasard)", counter, Modifier.weight(1f), KeyboardType.Number) { counter = it }
                Field("Marge px", margin, Modifier.weight(1f), KeyboardType.Number) { margin = it }
            }
            SwitchRow("En boucle jusqu'à l'arrêt", looped) { looped = it }
            SwitchRow("Accepter une surface mise à l'échelle (pixels NON exacts, essais)", allowScaled) { allowScaled = it }
            SwitchRow(
                "Plein écran sans habillage (barres du système masquées, pas de barre « Arrêter » : arrêt par un appui " +
                    "n'importe où, la touche retour ou la mise en veille)",
                fullScreen,
            ) { fullScreen = it }
            SwitchRow(
                "Portrait (trame plus haute que large : relue par le récepteur du dépôt en simulation, jamais filmée ; " +
                    "une webcam couchée en perd une grande part)",
                portrait,
            ) { portrait = it }
            message?.let { Text(it, color = if (it.startsWith("Enregistré")) VqBrand.VerifiedText else VqBrand.Error) }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = {
                    val b = build()
                    val p = b?.problem() ?: if (b == null) "valeur numérique illisible" else null
                    if (b != null && p == null) {
                        store.save(b)
                        s = b
                        message = "Enregistré : ${b.summary()}"
                    } else {
                        message = p
                    }
                }) { Text("Enregistrer") }
                OutlinedButton(onClick = {
                    store.reset()
                    val d = store.load()
                    s = d
                    program = d.program
                    code = d.code.toString()
                    cell = d.cell.toString()
                    module = ""
                    stateMs = TxCadence.formatMs(d.stateMs).removeSuffix(" ms")
                    epsilon = d.epsilon.toString()
                    threads = d.renderThreads.toString()
                    counter = ""
                    margin = d.marginPx.toString()
                    looped = d.looped
                    allowScaled = d.allowScaled
                    fullScreen = d.fullScreen
                    portrait = d.portrait
                    message = "Enregistré : défauts rétablis"
                }) { Text("Défauts") }
            }
        }
        BrandCard("Réception") {
            Text(
                "Les réglages scientifiques de la réception (modes, caméra, diagnostics, mode rapide FF1) " +
                    "sont dans le récepteur existant, inchangé.",
                style = MaterialTheme.typography.bodySmall,
                color = VqBrand.MutedDark,
            )
            OutlinedButton(onClick = openReceiver) { Text("Ouvrir le récepteur") }
        }
    }
}

@Composable
private fun Field(
    label: String,
    value: String,
    modifier: Modifier = Modifier,
    keyboard: KeyboardType = KeyboardType.Text,
    onChange: (String) -> Unit,
) {
    OutlinedTextField(
        value = value,
        onValueChange = onChange,
        label = { Text(label, style = MaterialTheme.typography.labelSmall) },
        singleLine = true,
        keyboardOptions = KeyboardOptions(keyboardType = keyboard),
        textStyle = MaterialTheme.typography.bodyMedium.copy(fontFamily = VqBrand.Mono),
        modifier = modifier.fillMaxWidth(),
    )
}

@Composable
private fun SwitchRow(label: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Text(label, Modifier.weight(1f), style = MaterialTheme.typography.bodySmall)
        Switch(checked = checked, onCheckedChange = onChange)
    }
}
