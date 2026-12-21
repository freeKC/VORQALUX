package com.vorqalux.receiver.start

import java.util.Locale

/**
 * Langue de l'interface du parcours grand public ([PlainText]) : français ou anglais, d'après les
 * langues du système (IND-I2-26).
 */
enum class UiLanguage {
    FR,
    EN,
    ;

    companion object {
        /**
         * Langue retenue pour les langues du système [locales], dans leur ordre de préférence :
         * la première qui est le français ou l'anglais, quelle que soit la région (fr-CA, fr-BE,
         * en-GB…) ; aucune des deux, ou liste vide : anglais. Les ressources values (anglais),
         * values-en et values-fr (libellé de la feuille de partage) sont rangées pour qu'Android 7
         * et plus, qui parcourt la même liste dans le même ordre, fasse le même choix (déduit de
         * sa documentation, non essayé sur un téléphone).
         */
        fun pick(locales: List<Locale>): UiLanguage {
            for (l in locales) {
                when (l.language) {
                    "fr" -> return FR
                    "en" -> return EN
                }
            }
            return EN
        }

        /** Langues actuelles du système (Android), dans l'ordre de préférence. */
        fun system(): UiLanguage {
            val list = android.os.LocaleList.getDefault()
            return pick((0 until list.size()).map { list[it] })
        }
    }
}
