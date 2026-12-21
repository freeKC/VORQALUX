package com.vorqalux.receiver.start

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.vorqalux.receiver.BuildConfig
import com.vorqalux.receiver.MainActivity
import com.vorqalux.receiver.R
import com.vorqalux.receiver.tx.SendActivity
import com.vorqalux.receiver.tx.TxConsentStore
import com.vorqalux.receiver.tx.TxCadence
import com.vorqalux.receiver.tx.TxSettings
import com.vorqalux.receiver.tx.TxSettingsStore

/**
 * Accueil de l'application, parcours grand public : deux actions, « Envoyer » (émission par
 * l'écran, réglages automatiques) et « Recevoir » (réception par la caméra, réglages automatiques,
 * accord demandé pour chaque fichier), sans terme technique ni choix à faire. Les outils scientifiques
 * (réglages de l'émission, écrans techniques, récepteur d'origine P0, diagnostics, traces) sont
 * derrière une entrée discrète : « À propos » en bas de l'accueil, puis « Outils experts ».
 */
class HomeActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Langue de l'interface : celle du système, relue à chaque création (changement de langue compris).
        PlainText.followSystem()
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
        )
        val startAdvanced = intent?.getBooleanExtra(EXTRA_ADVANCED, false) == true
        setContent {
            VqBrandTheme {
                Surface(Modifier.fillMaxSize(), color = VqBrand.DeepSpace) {
                    var page by rememberSaveable { mutableStateOf(if (startAdvanced) PAGE_ADVANCED else PAGE_HOME) }
                    // Retour : réglages, puis outils experts, puis À propos, puis accueil (ouverture
                    // directe des réglages depuis l'écran technique d'envoi : retour à cet écran).
                    BackHandler(enabled = page != PAGE_HOME && !(startAdvanced && page == PAGE_ADVANCED)) {
                        page = when (page) {
                            PAGE_ADVANCED -> PAGE_EXPERTS
                            PAGE_EXPERTS -> PAGE_ABOUT
                            else -> PAGE_HOME
                        }
                    }
                    when (page) {
                        PAGE_ADVANCED -> AdvancedScreen(onBack = { if (startAdvanced) finish() else page = PAGE_EXPERTS })
                        PAGE_EXPERTS -> ExpertsScreen(
                            onBack = { page = PAGE_ABOUT },
                            openSendTechnical = {
                                startActivity(Intent(this, SendActivity::class.java).putExtra(SendActivity.EXTRA_EXPERT, true))
                            },
                            openSendSettings = { page = PAGE_ADVANCED },
                            openFastTechnical = {
                                startActivity(
                                    Intent(this, MainActivity::class.java)
                                        .putExtra(MainActivity.EXTRA_SCREEN, MainActivity.SCREEN_FAST),
                                )
                            },
                            openReceiver = {
                                startActivity(
                                    Intent(this, MainActivity::class.java)
                                        .putExtra(MainActivity.EXTRA_SCREEN, MainActivity.SCREEN_HOME),
                                )
                            },
                        )
                        PAGE_ABOUT -> AboutScreen(onBack = { page = PAGE_HOME }, openExperts = { page = PAGE_EXPERTS })
                        else -> HomeScreen(
                            send = { startActivity(Intent(this, SendActivity::class.java)) },
                            receive = {
                                startActivity(
                                    Intent(this, MainActivity::class.java)
                                        .putExtra(MainActivity.EXTRA_SCREEN, MainActivity.SCREEN_RECEIVE),
                                )
                            },
                            about = { page = PAGE_ABOUT },
                        )
                    }
                }
            }
        }
    }

    companion object {
        /** Ouvre directement les réglages de l'émission (depuis l'écran technique d'envoi). */
        const val EXTRA_ADVANCED = "vq_mode_avance"

        private const val PAGE_HOME = "accueil"
        private const val PAGE_ABOUT = "a_propos"
        private const val PAGE_EXPERTS = "outils_experts"
        private const val PAGE_ADVANCED = "reglages_emission"
    }
}

/** Accueil : logo, nom, une phrase, « Envoyer » et « Recevoir » ; « À propos » discret en bas. */
@Composable
private fun HomeScreen(send: () -> Unit, receive: () -> Unit, about: () -> Unit) {
    Column(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .verticalScroll(rememberScrollState())
            .padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Spacer(Modifier.height(24.dp))
        Box(
            Modifier
                .size(96.dp)
                .clip(RoundedCornerShape(24.dp))
                .background(VqBrand.Card),
            contentAlignment = Alignment.Center,
        ) {
            Image(painterResource(R.drawable.ic_launcher_foreground), contentDescription = null, modifier = Modifier.size(96.dp))
        }
        Text("VORQALUX", style = MaterialTheme.typography.displaySmall, fontWeight = FontWeight.Bold, color = VqBrand.LightSurface)
        Text(
            PlainText.HOME_SENTENCE,
            style = MaterialTheme.typography.titleMedium,
            color = VqBrand.PhotonBlue,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(16.dp))
        val col = Modifier.widthIn(max = 420.dp).fillMaxWidth()
        Button(onClick = send, modifier = col.height(72.dp)) {
            Text(PlainText.SEND, style = MaterialTheme.typography.titleLarge)
        }
        Text(PlainText.HOME_SEND_LINE, style = MaterialTheme.typography.bodyMedium, color = VqBrand.MutedDark, textAlign = TextAlign.Center)
        Spacer(Modifier.height(8.dp))
        Button(
            onClick = receive,
            modifier = col.height(72.dp),
            colors = ButtonDefaults.buttonColors(containerColor = VqBrand.Spectrum, contentColor = VqBrand.DeepSpace),
        ) {
            Text(PlainText.RECEIVE, style = MaterialTheme.typography.titleLarge)
        }
        Text(PlainText.HOME_RECEIVE_LINE, style = MaterialTheme.typography.bodyMedium, color = VqBrand.MutedDark, textAlign = TextAlign.Center)
        Spacer(Modifier.height(24.dp))
        TextButton(onClick = about) { Text(PlainText.ABOUT, style = MaterialTheme.typography.bodySmall, color = VqBrand.MutedDark) }
    }
}

/** À propos : version, fonctionnement hors ligne, avertissement d'écran clignotant, lien « Outils experts ». */
@Composable
private fun AboutScreen(onBack: () -> Unit, openExperts: () -> Unit) {
    Column(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            TextButton(onClick = onBack) { Text("‹ ${PlainText.BACK}") }
            Text(PlainText.ABOUT, style = MaterialTheme.typography.titleLarge)
        }
        BrandCard("VORQALUX") {
            Text(PlainText.aboutVersion(BuildConfig.VERSION_NAME), style = MaterialTheme.typography.bodyMedium)
            Text(PlainText.ABOUT_OFFLINE, style = MaterialTheme.typography.bodySmall, color = VqBrand.MutedDark)
        }
        // Avertissement de scintillement : validé une fois par appareil (décision du propriétaire du
        // 2026-12-13), revu et retiré ici.
        val context = androidx.compose.ui.platform.LocalContext.current
        val consentStore = remember { TxConsentStore(context) }
        var consent by remember { mutableStateOf(consentStore.given()) }
        BrandCard(PlainText.ABOUT_FLICKER_TITLE) {
            Text(PlainText.TX_SAFETY_TEXT, style = MaterialTheme.typography.bodySmall)
            Text(
                if (consent) PlainText.ABOUT_CONSENT_GIVEN else PlainText.ABOUT_CONSENT_NONE,
                style = MaterialTheme.typography.bodySmall,
                color = VqBrand.MutedDark,
            )
            if (consent) {
                OutlinedButton(onClick = {
                    consentStore.withdraw()
                    consent = false
                }) { Text(PlainText.ABOUT_WITHDRAW) }
            }
        }
        Spacer(Modifier.height(8.dp))
        TextButton(onClick = openExperts) { Text(PlainText.EXPERT_TOOLS, color = VqBrand.MutedDark) }
    }
}

/**
 * Outils experts : tout ce qui existait avant le parcours simple, inchangé. Les réglages faits
 * ici ne s'appliquent qu'aux écrans techniques : « Envoyer » et « Recevoir » de l'accueil gardent
 * toujours les réglages par défaut.
 */
@Composable
private fun ExpertsScreen(
    onBack: () -> Unit,
    openSendTechnical: () -> Unit,
    openSendSettings: () -> Unit,
    openFastTechnical: () -> Unit,
    openReceiver: () -> Unit,
) {
    Column(
        Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            TextButton(onClick = onBack) { Text("‹ ${PlainText.BACK}") }
            Text(PlainText.EXPERT_TOOLS, style = MaterialTheme.typography.titleLarge)
        }
        // Écrans de recherche non traduits (IND-I2-26) : dit dans la langue de l'interface.
        Text(PlainText.EXPERT_TOOLS_FRENCH_ONLY, style = MaterialTheme.typography.bodyMedium)
        Text(
            "Outils du prototype de recherche (mesures, essais). « Envoyer » et « Recevoir » de l'accueil " +
                "emploient toujours les réglages par défaut (émission FF1 de référence sous l'habillage ; " +
                "réception rapide FF1 pose 8 ms, ISO 110, 4 fils, trace native) ; « Recevoir » demande " +
                "l'accord avant chaque fichier annoncé ; « Envoyer » et le partage démarrent seuls après un " +
                "compte à rebours de 2 s une fois l'avertissement validé (décision du propriétaire du " +
                "2026-12-13) ; les réglages enregistrés ici ne valent que " +
                "pour les écrans techniques ci-dessous.",
            style = MaterialTheme.typography.bodySmall,
            color = VqBrand.MutedDark,
        )
        BrandCard("Émission (profil rapide FF1 / FF1-H, EXPÉRIMENTAL)") {
            Text(
                "Écran technique : trame prévue, réglages de l'émission, bilan, journaux.",
                style = MaterialTheme.typography.bodySmall,
                color = VqBrand.MutedDark,
            )
            OutlinedButton(onClick = openSendTechnical) { Text("Écran technique d'émission") }
            OutlinedButton(onClick = openSendSettings) { Text("Réglages de l'émission (mode avancé)") }
        }
        BrandCard("Réception") {
            Text(
                "Réception rapide FF1 : écran technique (pose, ISO, fils, trace, débits, files, chauffe), " +
                    "confirmation manuelle du manifeste. Récepteur complet : profil universel P0 (« Scanner »), " +
                    "reprises, réglages de la caméra, diagnostics, traces.",
                style = MaterialTheme.typography.bodySmall,
                color = VqBrand.MutedDark,
            )
            OutlinedButton(onClick = openFastTechnical) { Text("Réception rapide (écran technique)") }
            OutlinedButton(onClick = openReceiver) { Text("Ouvrir le récepteur complet") }
        }
    }
}

/**
 * Mode avancé : réglages scientifiques de l'émission (gardés dans les préférences privées), pour
 * l'écran technique d'émission seulement ; le parcours simple « Envoyer » emploie les défauts.
 */
@Composable
private fun AdvancedScreen(onBack: () -> Unit) {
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
                "Réglages de l'écran technique d'émission (Outils experts) ; « Envoyer » de l'accueil emploie " +
                    "toujours les défauts. Défauts : émission pour une webcam, type robuste c6:0 (programme ${TxSettings.DEFAULT_PROGRAM}, " +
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
